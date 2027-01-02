use std::collections::HashSet;
use std::fmt::{self, Display, Formatter};
use std::path::{Path, PathBuf};

use super::comparable_path::ComparablePath;
use super::disk_place::{DiskIdentity, DiskPlace};
use super::link_chain::list_links_to;
use super::location::resolve_existing_part;
use super::protected::open_caches::{ExactSpellings, OpenCaches};
use super::system::System;
use super::unasked_mount::{ServedMounts, UnaskedMount};
use crate::platform::metadata;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    Exact,
    DirectContents,
    Subtree,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlap {
    Same,
    Inside,
    DirectlyInside,
    Holds,
    MayBe,
}

impl Display for Overlap {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        formatter.write_str(match self {
            Self::Same => "is",
            Self::Inside => "is inside",
            Self::DirectlyInside => "is at the top level of",
            Self::Holds => "contains",
            Self::MayBe => "may be another name of",
        })
    }
}

#[derive(Debug)]
pub(super) struct ForbiddenFolder {
    system: System,
    path: PathBuf,
    reach: Reach,
    places: Vec<ComparablePath>,
    openings: Vec<ComparablePath>,
    may_be_opened_whole: bool,
    open_caches: Option<OpenCaches>,
    identities: HashSet<DiskIdentity>,
    holders: HashSet<DiskIdentity>,
    unasked: Option<UnaskedMount>,
}

impl ForbiddenFolder {
    pub fn new(system: System, path: PathBuf, reach: Reach) -> Self {
        Self {
            system,
            places: vec![ComparablePath::new(system, &path)],
            path,
            reach,
            openings: Vec::new(),
            may_be_opened_whole: false,
            open_caches: None,
            identities: HashSet::new(),
            holders: HashSet::new(),
            unasked: None,
        }
    }

    pub fn open_for(self, openings: Vec<ComparablePath>, may_be_opened_whole: bool) -> Self {
        Self {
            openings,
            may_be_opened_whole,
            ..self
        }
    }

    pub fn open_caches_of_row(self, row: &str) -> Self {
        let mut open_caches = OpenCaches::of_row(self.system, row);
        if let Some(open_caches) = &mut open_caches {
            open_caches.add_place(&self.path);
        }
        Self {
            open_caches,
            ..self
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn learn_without_asking(&mut self, served: &ServedMounts) {
        let way = served.find_way_to(&self.path);
        let Some(way) = way.filter(|_| self.open_caches.is_none()) else {
            return self.learn_from_disk();
        };
        let mount = way.mount.place().to_path_buf();
        self.places.push(ComparablePath::new(self.system, &mount));
        for link in &way.links {
            self.identities.extend(read_identity(link));
        }
        for place in way.links.iter().chain([&self.path, &mount]) {
            self.holders
                .extend(place.ancestors().skip(1).filter_map(read_identity));
        }
        self.unasked = Some(way.mount);
    }

    pub fn reach(&self) -> Reach {
        self.reach
    }

    pub fn learn_from_disk(&mut self) {
        let real_path = resolve_existing_part(&self.path);
        self.places
            .push(ComparablePath::new(self.system, &real_path));
        if let Some(open_caches) = &mut self.open_caches {
            open_caches.add_place(&real_path);
        }
        let links = list_links_to(&self.path);
        for place in links.iter().chain([&self.path, &real_path]) {
            self.identities.extend(read_identity(place));
            self.holders
                .extend(place.ancestors().skip(1).filter_map(read_identity));
        }
    }

    pub fn find_overlap_by_path(
        &self,
        spelling: &ComparablePath,
        item: &ComparablePath,
    ) -> Option<Overlap> {
        if self.is_open_for(item) {
            return None;
        }
        self.places
            .iter()
            .find_map(|place| self.compare(place, spelling))
    }

    pub fn is_at_or_below(&self, place: &ComparablePath) -> bool {
        let mut places = self.places.iter();
        places.any(|own| place.is_same_or_above(own))
    }

    pub fn find_overlap_on_disk(
        &self,
        item: &ComparablePath,
        found: &DiskPlace,
    ) -> Option<Overlap> {
        if self.is_open_for(item) {
            None
        } else if self.identities.contains(&found.own) {
            Some(Overlap::Same)
        } else if self.holders.contains(&found.own) {
            Some(Overlap::Holds)
        } else {
            let known = self.find_folder_above(found, |folder| self.identities.contains(folder));
            known.or_else(|| self.find_overlap_with_the_unasked(found))
        }
    }

    pub fn opens_a_cache_for(&self, item: &ExactSpellings) -> bool {
        let open_caches = self.open_caches.as_ref();
        open_caches.is_some_and(|caches| caches.cover(item))
    }

    pub fn find_only_place_above<'a>(&self, item: &'a Path, found: &DiskPlace) -> Option<&'a Path> {
        let folders_above = item.ancestors().skip(1).zip(&found.folders_above);
        let mut own_places = folders_above.filter(|(_, folder)| self.identities.contains(folder));
        let (place, _) = own_places.next()?;
        let is_only_place = own_places.next().is_none();
        let open_caches = self.open_caches.as_ref()?;
        (is_only_place && open_caches.is_a_place(place)).then_some(place)
    }

    pub fn count_names_below(&self, item: &ComparablePath) -> Option<usize> {
        self.places
            .iter()
            .find_map(|place| place.count_names_below(item))
    }

    pub fn count_names_below_on_disk(&self, found: &DiskPlace) -> Option<usize> {
        let mut folders_above = found.folders_above.iter();
        let position = folders_above.position(|folder| self.identities.contains(folder))?;
        Some(position + 1)
    }

    fn find_overlap_with_the_unasked(&self, found: &DiskPlace) -> Option<Overlap> {
        let unasked = self.unasked.as_ref()?;
        if !found.touches(unasked.device()) {
            return None;
        }
        match unasked.ask() {
            None => Some(Overlap::MayBe),
            Some(identity) if identity == found.own => Some(Overlap::Same),
            Some(identity) => self.find_folder_above(found, |folder| *folder == identity),
        }
    }

    fn find_folder_above(
        &self,
        found: &DiskPlace,
        is_it: impl Fn(&DiskIdentity) -> bool,
    ) -> Option<Overlap> {
        let mut folders_above = found.folders_above.iter();
        match self.reach {
            Reach::Exact => None,
            Reach::DirectContents => folders_above
                .next()
                .is_some_and(is_it)
                .then_some(Overlap::DirectlyInside),
            Reach::Subtree => folders_above.any(is_it).then_some(Overlap::Inside),
        }
    }

    fn compare(&self, place: &ComparablePath, item: &ComparablePath) -> Option<Overlap> {
        if place == item {
            return Some(Overlap::Same);
        }
        if item.is_above(place) {
            return Some(Overlap::Holds);
        }
        match self.reach {
            Reach::Exact => None,
            Reach::DirectContents => place
                .is_directly_above(item)
                .then_some(Overlap::DirectlyInside),
            Reach::Subtree => place.is_above(item).then_some(Overlap::Inside),
        }
    }

    fn is_open_for(&self, item: &ComparablePath) -> bool {
        self.openings.iter().any(|opening| {
            opening.is_same_or_above(item)
                && self.places.iter().any(|place| {
                    place.is_above(opening) || (self.may_be_opened_whole && place == opening)
                })
        })
    }
}

fn read_identity(path: &Path) -> Option<DiskIdentity> {
    Some(metadata(path).ok()?.identity.into())
}
