use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use super::folders::Search;
use super::item::{choose_method, describe};
use super::survey::{Installer, Seen, Surroundings, Survey};
use crate::model::{CancelToken, Provider, ProviderError, ScanEvent, Tool};
use crate::platform::Dirs;
use crate::providers::folder_reasons::{explain_unreadable_folders, stop_if_cancelled};
use crate::scan::Walker;

pub struct Installers {
    pub folders: Vec<PathBuf>,
    pub dirs: Dirs,
    pub walker: Arc<Walker>,
    pub is_permanent: bool,
    pub least_age_days: u32,
}

#[derive(Default)]
struct LeftAlone {
    too_young: usize,
    of_unknown_age: usize,
    online_only: usize,
    unreadable: usize,
}

impl Provider for Installers {
    fn tool(&self) -> Tool {
        Tool::Installer
    }

    fn scan(&self, cancel: &CancelToken, events: &Sender<ScanEvent>) -> Result<(), ProviderError> {
        self.scan_in(&Surroundings::of_this_computer(), cancel, events)
    }
}

impl Installers {
    pub(super) fn scan_in(
        &self,
        surroundings: &Surroundings,
        cancel: &CancelToken,
        events: &Sender<ScanEvent>,
    ) -> Result<(), ProviderError> {
        let mounts = self.walker.mounts();
        let survey = Survey::new(
            &self.dirs,
            &self.folders,
            mounts,
            self.least_age_days,
            surroundings,
        );
        let search = Search::run(&self.folders, &self.dirs.home, mounts, None);
        let mut left_alone = LeftAlone::default();
        for place in search.files {
            stop_if_cancelled(cancel)?;
            match survey.look_at(place) {
                Seen::Installer(installer) => self.offer(&installer, cancel, events),
                Seen::TooYoung => left_alone.too_young += 1,
                Seen::AgeUnknown => left_alone.of_unknown_age += 1,
                Seen::OnlineOnly => left_alone.online_only += 1,
                Seen::Unreadable => left_alone.unreadable += 1,
                Seen::SomethingElse => {}
            }
        }
        let mounted = search.mounted.iter().map(|folder| {
            format!("'{folder}' is another disk or a mounted folder, so it is not searched.")
        });
        let missing = search.left_out.into_iter().chain(mounted);
        let unreadable = (search.unreadable > 0)
            .then(|| explain_unreadable_folders(search.unreadable, "Installers"));
        for note in missing.chain(unreadable) {
            let _ = events.send(ScanEvent::Missed(note));
        }
        left_alone.tell(self.least_age_days, events);
        stop_if_cancelled(cancel)
    }

    fn offer(&self, installer: &Installer, cancel: &CancelToken, events: &Sender<ScanEvent>) {
        let item = describe(installer, choose_method(self.is_permanent));
        let id = item.id.clone();
        let measured = self.walker.measure(&installer.path, cancel);
        let _ = events.send(ScanEvent::Item(item));
        let _ = events.send(ScanEvent::Sized {
            id,
            size: measured.size,
            last_used: Some(installer.newest),
            preselected: false,
            added_reasons: Vec::new(),
        });
    }
}

impl LeftAlone {
    fn tell(&self, least_age_days: u32, events: &Sender<ScanEvent>) {
        let too_young = format!(
            "Installers that came less than {least_age_days} days ago, so they are not listed: {}.",
            self.too_young
        );
        let online_only = format!(
            "Files with the name of an installer that are not on this disk, only online, so they were not opened: {}.",
            self.online_only
        );
        let of_unknown_age = format!(
            "Installers left out because the disk does not say when they came: {}.",
            self.of_unknown_age
        );
        let unreadable = format!(
            "Files with the name of an installer that could not be read: {}.",
            self.unreadable
        );
        for (count, event) in [
            (self.too_young, ScanEvent::Note(too_young)),
            (self.online_only, ScanEvent::Note(online_only)),
            (self.of_unknown_age, ScanEvent::Missed(of_unknown_age)),
            (self.unreadable, ScanEvent::Missed(unreadable)),
        ] {
            if count > 0 {
                let _ = events.send(event);
            }
        }
    }
}
