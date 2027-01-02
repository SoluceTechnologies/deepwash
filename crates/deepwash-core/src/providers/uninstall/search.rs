use std::path::PathBuf;

use super::ordinary_path::{enter_folders, find_entry, resolve_start};
use super::places::{HOME, LOCAL_DATA_OF_WINDOWS, Place, list_places};
use super::shared::{Claim, Neighbours, read_trace};
use super::{LeftAlone, Leftover, Leftovers, Tie};
use crate::applications::{Agent, Application, Installed, find_agents};
use crate::platform::{Dirs, Mounts, VariableLookup, resolve_path};
use crate::safety::{ProtectionForecast, System, find_protection};

const VARIABLE_OF_LOCAL_DATA: &str = "LOCALAPPDATA";

pub(super) struct Search<'a> {
    pub system: System,
    pub dirs: &'a Dirs,
    pub mounts: &'a Mounts,
    pub find_variable: VariableLookup<'a>,
}

impl Search<'_> {
    pub fn find(&self, application: &Application, installed: &Installed) -> Leftovers {
        let mut leftovers = Leftovers::default();
        let stays = application.locked.is_some();
        if stays || find_protection(self.system, application).is_some() {
            return leftovers;
        }
        let neighbours = Neighbours::of(application, installed);
        for identifier in &application.identifiers {
            let Some((trace, text)) = read_trace(identifier) else {
                continue;
            };
            let places = list_places(self.system).iter();
            let mut places = places.filter(|place| place.trace == trace).peekable();
            if places.peek().is_none() {
                continue;
            }
            let claim = neighbours.judge_identifier(trace, text);
            for place in places {
                let found = match place.tie {
                    Tie::Identifier => self.look_at(place, text, &claim),
                    Tie::NameInInformation => {
                        self.look_at_name(place, application, &neighbours, &claim)
                    }
                    Tie::Program => self.look_at_agents(place, application, &neighbours, &claim),
                };
                leftovers.take(found);
            }
        }
        self.leave_protected_places_alone(leftovers)
    }

    fn look_at_name(
        &self,
        place: &Place,
        application: &Application,
        neighbours: &Neighbours,
        claim_to_the_identifier: &Claim,
    ) -> Leftovers {
        let Some(name) = application.name_in_information.as_deref() else {
            return Leftovers::default();
        };
        match claim_to_the_identifier {
            Claim::Alone => self.look_at(place, name, &neighbours.judge_name(name)),
            claim => self.look_at(place, name, claim),
        }
    }

    fn look_at_agents(
        &self,
        place: &Place,
        application: &Application,
        neighbours: &Neighbours,
        claim: &Claim,
    ) -> Leftovers {
        let mut leftovers = Leftovers::default();
        let folder = match self.locate_folder(place) {
            Ok(folder) => folder,
            Err(problem) => {
                leftovers.leave_alone(problem);
                return leftovers;
            }
        };
        let (Some(folder), Some(bundle)) = (folder, application.place.as_deref()) else {
            return leftovers;
        };
        let agents = match find_agents(self.mounts, &folder, bundle) {
            Ok(agents) => agents,
            Err(why) => {
                leftovers.leave_alone(LeftAlone::new(&folder, why));
                return leftovers;
            }
        };
        for Agent { file, label } in agents {
            let stem = file.trim_end_matches(".plist");
            let owner = neighbours.find_owner_of_agent(&[&label, stem]);
            let claim = owner.map_or_else(
                || claim.clone(),
                |owner| Claim::Shared(format!("its name says that it belongs to '{}'", owner.name)),
            );
            leftovers.take(self.look_at(place, &file, &claim));
        }
        leftovers
    }

    fn look_at(&self, place: &Place, text: &str, claim: &Claim) -> Leftovers {
        let mut leftovers = Leftovers::default();
        match self.locate(place, text) {
            Ok(None) => {}
            Ok(Some(path)) => match claim.find_objection(place.kind) {
                Some(why) => leftovers.leave_alone(LeftAlone::new(&path, why)),
                None => leftovers.add(Leftover {
                    path,
                    kind: place.kind,
                    tie: place.tie,
                }),
            },
            Err(problem) => leftovers.leave_alone(problem),
        }
        leftovers
    }

    fn locate(&self, place: &Place, text: &str) -> Result<Option<PathBuf>, LeftAlone> {
        let (Some(start), Some(names)) = (self.find_start(place), place.write_names(text)) else {
            return Ok(None);
        };
        find_entry(self.mounts, &resolve_start(self.mounts, &start)?, &names)
    }

    fn locate_folder(&self, place: &Place) -> Result<Option<PathBuf>, LeftAlone> {
        let Some(start) = self.find_start(place) else {
            return Ok(None);
        };
        let start = resolve_start(self.mounts, &start)?;
        enter_folders(self.mounts, &start, &place.list_shared_folders())
    }

    fn find_start(&self, place: &Place) -> Option<PathBuf> {
        match place.start() {
            HOME => Some(self.dirs.home.clone()),
            LOCAL_DATA_OF_WINDOWS => {
                let folder = (self.find_variable)(VARIABLE_OF_LOCAL_DATA).map(PathBuf::from);
                folder.filter(|folder| folder.is_absolute())
            }
            _ => None,
        }
    }

    fn leave_protected_places_alone(&self, mut leftovers: Leftovers) -> Leftovers {
        if leftovers.found.is_empty() {
            return leftovers;
        }
        let home = resolve_path(&self.dirs.home).unwrap_or_else(|_| self.dirs.home.clone());
        let dirs = Dirs {
            home,
            ..self.dirs.clone()
        };
        let protection = ProtectionForecast::new(self.system, &dirs, self.find_variable);
        for leftover in std::mem::take(&mut leftovers.found) {
            match protection.find_refusal(&leftover.path) {
                Some(why) => leftovers.leave_alone(LeftAlone::new(&leftover.path, why)),
                None => leftovers.add(leftover),
            }
        }
        leftovers
    }
}

impl Leftovers {
    fn take(&mut self, more: Self) {
        more.found.into_iter().for_each(|found| self.add(found));
        let left_alone = more.left_alone.into_iter();
        left_alone.for_each(|place| self.leave_alone(place));
    }
}
