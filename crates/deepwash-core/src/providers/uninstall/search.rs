use std::collections::{HashMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};

use super::disk::Disk;
use super::findings::Findings;
use super::neighbours::Neighbours;
use super::places::{Place, list_places};
use super::shared::{Claim, judge, read_trace};
use super::{LeftAlone, Leftovers, Tie};
use crate::applications::{Application, Identifier, Installed, TraceKind};
use crate::platform::{Dirs, Mounts, VariableLookup, open_ordinary_file};
use crate::providers::privacy_of_macos::FILE_BEHIND_FULL_DISK_ACCESS;
use crate::safety::{ProtectionForecast, Reach, System, find_protection};

const VARIABLE_OF_LOCAL_DATA: &str = "LOCALAPPDATA";
const STILL_THERE: &str = "the application is still there";

pub(super) struct Surroundings<'a> {
    pub system: System,
    pub reach: Reach,
    pub dirs: &'a Dirs,
    pub mounts: Mounts,
    pub find_variable: VariableLookup<'a>,
    pub has_full_disk_access: bool,
}

pub(super) struct InstalledPlace<'a> {
    pub application: &'a Application,
    pub is_listed: bool,
}

pub struct Search<'a> {
    pub(super) system: System,
    pub(super) disk: Disk,
    pub(super) root: PathBuf,
    pub(super) home: PathBuf,
    pub(super) local_data: Option<PathBuf>,
    pub(super) protection: ProtectionForecast,
    pub(super) installed: &'a Installed,
    pub(super) applications_below: HashMap<PathBuf, Vec<InstalledPlace<'a>>>,
    pub(super) hides_other_applications: bool,
}

impl<'a> Search<'a> {
    pub fn new(installed: &'a Installed, dirs: &Dirs) -> Result<Self, LeftAlone> {
        let mounts = Mounts::load().map_err(|error| {
            let why = format!("the list of mounted disks cannot be read: {error}");
            LeftAlone::new(&dirs.home, why)
        })?;
        let surroundings = Surroundings {
            system: System::CURRENT,
            reach: Reach::of_this_run(),
            dirs,
            mounts,
            find_variable: &|name| env::var_os(name),
            has_full_disk_access: open_ordinary_file(&dirs.home.join(FILE_BEHIND_FULL_DISK_ACCESS))
                .is_ok(),
        };
        Self::build(surroundings, installed)
    }

    pub(super) fn build(
        surroundings: Surroundings,
        installed: &'a Installed,
    ) -> Result<Self, LeftAlone> {
        let Surroundings {
            system,
            reach,
            dirs,
            mounts,
            find_variable,
            has_full_disk_access,
        } = surroundings;
        let disk = Disk::new(mounts, &dirs.home, reach.clone());
        let home = disk.resolve(&dirs.home)?;
        let local_data = find_variable(VARIABLE_OF_LOCAL_DATA).map(PathBuf::from);
        let dirs = Dirs {
            home: home.clone(),
            ..dirs.clone()
        };
        let mut search = Self {
            system,
            disk,
            root: reach.root,
            home,
            local_data: local_data.filter(|folder| folder.is_absolute()),
            protection: ProtectionForecast::new(system, &dirs, find_variable),
            installed,
            applications_below: HashMap::new(),
            hides_other_applications: system == System::MacOs && !has_full_disk_access,
        };
        search.applications_below = search.locate_applications();
        Ok(search)
    }

    pub fn find_left_by(&self, application: &Application) -> Leftovers {
        self.find_left_when_all_go(application, &[application])
    }

    pub(super) fn find_left_when_all_go(
        &self,
        application: &Application,
        owners: &[&Application],
    ) -> Leftovers {
        let neighbours = Neighbours::of(owners, self.list_entries());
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
                judge(
                    trace,
                    text,
                    &neighbours,
                    self.installed.can_tell_what_is_gone(trace),
                )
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

    pub(super) fn read_well_formed<'text>(
        &self,
        identifier: &'text Identifier,
    ) -> Option<(TraceKind, &'text str)> {
        read_trace(identifier).filter(|_| identifier.is_well_formed())
    }

    pub(super) fn list_places_of(&self, trace: TraceKind) -> impl Iterator<Item = &'static Place> {
        let places = list_places(self.system).iter();
        places.filter(move |place| place.trace == trace)
    }

    pub(super) fn list_entries(&self) -> impl Iterator<Item = &'a Application> {
        let installed = self.installed;
        installed.applications.iter().chain(&installed.others)
    }

    pub(super) fn list_applications_below(
        &self,
        spellings: &[PathBuf],
    ) -> impl Iterator<Item = &InstalledPlace<'a>> {
        let found = spellings.iter();
        found
            .filter_map(|folder| self.applications_below.get(folder))
            .flatten()
    }

    fn locate_applications(&self) -> HashMap<PathBuf, Vec<InstalledPlace<'a>>> {
        let mut known = HashSet::new();
        let applications = self.installed.applications.iter().map(|one| (one, true));
        let others = self.installed.others.iter().map(|one| (one, false));
        let mut below: HashMap<PathBuf, Vec<InstalledPlace>> = HashMap::new();
        for (application, is_listed) in applications.chain(others) {
            let Some(place) = application.place.as_deref() else {
                continue;
            };
            if !known.insert(place) && !is_listed {
                continue;
            }
            let spellings = self.disk.list_spellings_of_a_place(place);
            let folders = spellings.iter().flat_map(|place| place.ancestors());
            let folders: HashSet<&Path> = folders.collect();
            for folder in folders {
                let places = below.entry(folder.to_path_buf()).or_default();
                places.push(InstalledPlace {
                    application,
                    is_listed,
                });
            }
        }
        below
    }
}
