use std::collections::HashSet;
use std::env;
use std::path::PathBuf;

use super::disk::Disk;
use super::findings::Findings;
use super::neighbours::Neighbours;
use super::places::{Place, list_places};
use super::shared::{Claim, WhatIsKnown, judge, read_trace};
use super::{LeftAlone, Leftovers, SearchedElsewhere, Tie};
use crate::applications::{Application, Identifier, Installed, Source, TraceKind};
use crate::platform::{Dirs, Mounts, VariableLookup};
use crate::safety::{ProtectionForecast, System, find_protection};

const VARIABLE_OF_LOCAL_DATA: &str = "LOCALAPPDATA";
const STILL_THERE: &str = "the application is still there";
const PART_OF_THE_SYSTEM: &str = "it belongs to a part of the system";

pub(super) struct Surroundings<'a> {
    pub system: System,
    pub dirs: &'a Dirs,
    pub mounts: Mounts,
    pub find_variable: VariableLookup<'a>,
}

pub struct Search<'a> {
    system: System,
    pub(super) disk: Disk,
    pub(super) home: PathBuf,
    pub(super) local_data: Option<PathBuf>,
    pub(super) protection: ProtectionForecast,
    installed: &'a Installed,
    elsewhere: Option<&'a SearchedElsewhere>,
    pub(super) places_of_applications: Vec<(PathBuf, &'a str)>,
}

impl<'a> Search<'a> {
    pub fn new(
        installed: &'a Installed,
        elsewhere: Option<&'a SearchedElsewhere>,
        dirs: &Dirs,
    ) -> Result<Self, LeftAlone> {
        let mounts = Mounts::load().map_err(|error| {
            let why = format!("the list of mounted disks cannot be read: {error}");
            LeftAlone::new(&dirs.home, why)
        })?;
        let surroundings = Surroundings {
            system: System::CURRENT,
            dirs,
            mounts,
            find_variable: &|name| env::var_os(name),
        };
        Self::build(surroundings, installed, elsewhere)
    }

    pub(super) fn build(
        surroundings: Surroundings,
        installed: &'a Installed,
        elsewhere: Option<&'a SearchedElsewhere>,
    ) -> Result<Self, LeftAlone> {
        let Surroundings {
            system,
            dirs,
            mounts,
            find_variable,
        } = surroundings;
        let disk = Disk::new(mounts);
        let home = disk.resolve(&dirs.home)?;
        let local_data = find_variable(VARIABLE_OF_LOCAL_DATA).map(PathBuf::from);
        let dirs = Dirs {
            home: home.clone(),
            ..dirs.clone()
        };
        let mut search = Self {
            system,
            disk,
            home,
            local_data: local_data.filter(|folder| folder.is_absolute()),
            protection: ProtectionForecast::new(system, &dirs, find_variable),
            installed,
            elsewhere,
            places_of_applications: Vec::new(),
        };
        search.places_of_applications = search.locate_applications();
        Ok(search)
    }

    pub fn find_left_by(&self, application: &Application) -> Leftovers {
        let neighbours = Neighbours::of(application, self.list_entries());
        let stays =
            application.locked.is_some() || find_protection(self.system, application).is_some();
        let mut findings = Findings::default();
        for identifier in &application.identifiers {
            let Some((trace, text)) = self.read_well_formed(identifier) else {
                continue;
            };
            let claim = if stays {
                Claim::Refused(STILL_THERE.into())
            } else {
                judge(trace, text, &neighbours, &self.tell_what_is_known(trace))
            };
            for place in self.list_places_of(trace) {
                match place.tie {
                    Tie::Identifier => self.look_at(place, text, None, &claim, &mut findings),
                    Tie::Program => {
                        self.look_at_agents(place, application, &neighbours, &claim, &mut findings);
                    }
                }
            }
            if trace == TraceKind::BundleIdentifier && self.system == System::MacOs {
                self.mention_group_containers(text, &mut findings);
            }
        }
        if self.system == System::MacOs {
            self.mention_folder_by_name(application, &mut findings);
        }
        findings.finish()
    }

    pub fn find_left_by_what_is_gone(&self, identifier: &Identifier) -> Leftovers {
        let mut findings = Findings::default();
        let Some((trace, text)) = self.read_well_formed(identifier) else {
            return findings.finish();
        };
        let gone = Application {
            identifiers: vec![identifier.clone()],
            ..Application::new(name_source(trace), text.into())
        };
        let claim = if find_protection(self.system, &gone).is_some() {
            Claim::Refused(PART_OF_THE_SYSTEM.into())
        } else {
            let neighbours = Neighbours::of_nobody(self.list_entries());
            judge(trace, text, &neighbours, &self.tell_what_is_known(trace)).refuse_every_doubt()
        };
        let places = self.list_places_of(trace);
        for place in places.filter(|place| place.tie == Tie::Identifier) {
            self.look_at(place, text, None, &claim, &mut findings);
        }
        findings.finish()
    }

    fn read_well_formed<'text>(
        &self,
        identifier: &'text Identifier,
    ) -> Option<(TraceKind, &'text str)> {
        read_trace(identifier).filter(|_| identifier.is_well_formed())
    }

    fn list_places_of(&self, trace: TraceKind) -> impl Iterator<Item = &'static Place> {
        let places = list_places(self.system).iter();
        places.filter(move |place| place.trace == trace)
    }

    fn list_entries(&self) -> impl Iterator<Item = &'a Application> {
        let elsewhere = self.elsewhere.iter().flat_map(|searched| &searched.found);
        let installed = self.installed;
        let listed = installed.applications.iter().chain(&installed.others);
        listed.chain(elsewhere)
    }

    fn tell_what_is_known(&self, trace: TraceKind) -> WhatIsKnown {
        let is_whole = |searched: &SearchedElsewhere| searched.unreadable.is_empty();
        WhatIsKnown {
            is_list_whole: self.installed.can_tell_what_is_gone(trace),
            is_searched_elsewhere: self.elsewhere.is_some_and(is_whole),
        }
    }

    fn locate_applications(&self) -> Vec<(PathBuf, &'a str)> {
        let mut known = HashSet::new();
        let entries = self.list_entries();
        let places = entries.filter_map(|entry| Some((entry.place.as_deref()?, &entry.name)));
        let places = places.filter(|(place, _)| known.insert(*place));
        let spelled = places.flat_map(|(place, name)| {
            let spellings = self.disk.list_spellings(place).into_iter();
            spellings.map(move |spelling| (spelling, name.as_str()))
        });
        spelled.collect()
    }
}

fn name_source(trace: TraceKind) -> Source {
    match trace {
        TraceKind::FlatpakData => Source::Flatpak { user: false },
        TraceKind::SnapData => Source::Snap,
        TraceKind::BundleIdentifier => Source::Bundle,
        TraceKind::StoreData => Source::Store,
    }
}
