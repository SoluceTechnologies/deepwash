use std::path::Path;

use super::listing::Problem;
use super::places::{Located, Places, Remark, Stays};
use super::spots::{Spot, Step};
use super::survey::Survey;
use crate::platform::{Kind, Meta};
use crate::rules::{Place, Rule, may_hold_data};

struct Search<'a> {
    survey: &'a Survey<'a>,
    rule: &'a Rule,
    root: &'a Path,
    moved_outside_by: Option<String>,
    has_no_link_before_it: bool,
    places: &'a mut Places,
}

impl Survey<'_> {
    pub fn locate(&self, rule: &Rule) -> Places {
        let mut places = Places::default();
        let of_this_system = rule.places.iter();
        for place in of_this_system.filter(|place| place.system == self.system()) {
            self.locate_place(rule, place, &mut places);
        }
        places
    }

    fn locate_place(&self, rule: &Rule, place: &Place, places: &mut Places) {
        let mut seen = Vec::new();
        let starts = self.starts();
        let strange = starts.list_strange_folders(&place.pattern);
        places.remarks.extend(strange);
        for spot in starts.list_spots(&place.pattern, place.moved_by.as_ref()) {
            let root = match self.resolve_folder(&spot.folder) {
                Ok(root) => root,
                Err(problem) => {
                    places.note_unreachable_spot(&spot, problem);
                    continue;
                }
            };
            if !self.concerns_what_is_wanted(&root, rule) {
                continue;
            }
            let steps = spot.steps.clone();
            if seen.contains(&(root.clone(), steps.clone())) {
                continue;
            }
            match self.check_proof(rule, place, &spot) {
                Ok(None) => {
                    let mut search = Search {
                        survey: self,
                        rule,
                        root: &root,
                        moved_outside_by: self.find_variable_that_leads_outside(&spot, &root),
                        has_no_link_before_it: spot.is_usual && root == spot.folder,
                        places: &mut *places,
                    };
                    search.follow(&root, &steps);
                }
                Ok(Some(remark)) => places.remarks.push(remark),
                Err(problem) => places.note_unreachable_spot(&spot, problem),
            }
            seen.push((root, steps));
        }
    }

    fn find_variable_that_leads_outside(&self, spot: &Spot, root: &Path) -> Option<String> {
        if let Some(variable) = spot.moved_outside_by {
            return Some(variable.to_string());
        }
        let moved_to = spot.moved_to.as_ref()?;
        (!self.is_inside_the_home(root)).then(|| moved_to.variable.clone())
    }

    fn check_proof(
        &self,
        rule: &Rule,
        place: &Place,
        spot: &Spot,
    ) -> Result<Option<Remark>, Problem> {
        let Some(moved_to) = &spot.moved_to else {
            return Ok(None);
        };
        let missing = self.find_missing_proof(&moved_to.folder, &place.proof)?;
        Ok(missing.map(|missing| Remark::NoProof {
            variable: moved_to.variable.clone(),
            folder: moved_to.folder.clone(),
            missing: missing.to_string(),
            owner: rule.name.clone(),
        }))
    }
}

impl Search<'_> {
    fn follow(&mut self, folder: &Path, steps: &[Step]) {
        let Some((step, next)) = steps.split_first() else {
            return;
        };
        match step {
            Step::Name(name) => self.follow_name(&folder.join(name), next),
            Step::AnyName => self.follow_matches(folder, next),
        }
    }

    fn follow_matches(&mut self, folder: &Path, next: &[Step]) {
        let needs_all = next.is_empty() && self.rule.versions.is_some();
        let listing = if needs_all {
            self.survey.list(folder)
        } else {
            self.survey.list_matches(folder)
        };
        let listing = match listing {
            Ok(listing) => listing,
            Err(problem) => return self.places.note_problem(folder, problem),
        };
        if let Some(reason) = &listing.unreadable_entry {
            let problem = Problem::Unreadable(reason.clone());
            self.places.note_problem(folder, problem);
        }
        for mount in &listing.remote_mounts {
            let problem = Problem::OnARemoteMount(mount.clone());
            self.places.note_problem(mount, problem);
        }
        for entry in &listing.entries {
            if self.survey.is_cancelled() {
                return;
            }
            if !may_hold_data(&entry.name.to_string_lossy()) {
                self.accept(&folder.join(&entry.name), &entry.meta, next);
            }
        }
    }

    fn follow_name(&mut self, path: &Path, next: &[Step]) {
        if !self.survey.concerns_what_is_wanted(path, self.rule) {
            return;
        }
        match self.survey.describe(path) {
            Ok(found) if found.kind == Kind::Symlink => {
                self.places.remarks.push(Remark::Link(path.to_path_buf()));
            }
            Ok(found) => self.accept(path, &found, next),
            Err(problem) => self.places.note_problem(path, problem),
        }
    }

    fn is_kept(&self, path: &Path) -> bool {
        let name = path.file_name();
        name.is_some_and(|name| self.rule.keeps(&name.to_string_lossy()))
    }

    fn accept(&mut self, path: &Path, found: &Meta, next: &[Step]) {
        match found.kind {
            Kind::Dir if !next.is_empty() => self.follow(path, next),
            Kind::Dir | Kind::File if next.is_empty() => self.add(path, found),
            Kind::Dir | Kind::File | Kind::Symlink | Kind::Other => {}
        }
    }

    fn add(&mut self, path: &Path, found: &Meta) {
        match self.survey.resolve(path) {
            Ok(path) if self.survey.is_around_what_must_stay(&path) => {
                self.places.remarks.push(Remark::AroundWhatMustStay(path));
            }
            Ok(path) if self.survey.hides_its_contents(&path) => self.places.hidden.push(path),
            Ok(path) if path.starts_with(self.root) => self.places.located.push(Located {
                stays: self.is_kept(&path).then_some(Stays::ForItsOwnRule),
                is_named_by_its_own_path: self.has_no_link_before_it,
                moved_outside_by: self.moved_outside_by.clone(),
                path,
                root: self.root.to_path_buf(),
                meta: found.clone(),
            }),
            Ok(_) => {}
            Err(problem) => self.places.note_problem(path, problem),
        }
    }
}
