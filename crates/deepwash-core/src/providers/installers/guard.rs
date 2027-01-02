use std::path::PathBuf;
use std::sync::Arc;

use super::folders::Search;
use super::item::{choose_method, describe};
use super::objection::Objection;
use super::survey::{Seen, Surroundings, Survey};
use crate::model::{CancelToken, Filters, Item};
use crate::platform::Dirs;
use crate::safety::Guard;
use crate::scan::Walker;

#[derive(Clone)]
pub struct InstallerGuard {
    pub folders: Vec<PathBuf>,
    pub dirs: Dirs,
    pub walker: Arc<Walker>,
    pub is_permanent: bool,
    pub least_age_days: u32,
    pub filters: Filters,
    pub cancel: CancelToken,
}

impl Guard for InstallerGuard {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        self.check(item, &Surroundings::of_this_computer())
            .map_err(|objection| objection.to_string())
    }
}

impl InstallerGuard {
    pub(super) fn check(&self, item: &Item, surroundings: &Surroundings) -> Result<(), Objection> {
        let path = item.find_path().ok_or(Objection::NotOffered)?;
        let mounts = self.walker.mounts();
        let search = Search::run(&self.folders, &self.dirs.home, mounts, Some(path));
        let mut places = search.files.into_iter();
        let place = places.find(|place| place.find_path() == path);
        let survey = Survey::new(
            &self.dirs,
            &self.folders,
            mounts,
            self.least_age_days,
            surroundings,
        );
        let seen = place.map(|place| survey.look_at(place));
        if self.cancel.is_cancelled() {
            return Err(Objection::Stopped);
        }
        let Some(Seen::Installer(installer)) = seen else {
            return Err(Objection::NotOffered);
        };
        if let Some(objection) = installer.objection {
            return Err(objection);
        }
        let now = describe(&installer, choose_method(self.is_permanent));
        let is_as_shown = now.target == item.target
            && now.details == item.details
            && now.last_used == item.last_used
            && now.risk == item.risk;
        if !is_as_shown {
            return Err(Objection::Changed);
        }
        if !self.filters.are_given() {
            return Ok(());
        }
        let size = self.walker.measure(path, &self.cancel).size;
        if self.filters.accept(size, now.last_used, surroundings.now) {
            Ok(())
        } else {
            Err(Objection::LeftOutByTheFilters)
        }
    }
}
