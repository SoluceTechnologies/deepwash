use std::path::PathBuf;
use std::time::SystemTime;

use super::Identifier;
use crate::model::{CancelToken, Size};
use crate::scan::Walker;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    Apt,
    Dnf,
    Zypper,
    Pacman,
    Snap,
    Flatpak { user: bool },
    AppImage,
    DesktopEntry,
    Bundle,
    Cask,
    Registered,
    Store,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marking {
    Ordinary,
    Needed(&'static str),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locked {
    System(&'static str),
    OtherOwner,
    NoUninstaller,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Application {
    pub source: Source,
    pub name: String,
    pub name_in_information: Option<String>,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub identifiers: Vec<Identifier>,
    pub place: Option<PathBuf>,
    pub size: Size,
    pub last_used: Option<SystemTime>,
    pub installed_by_hand: Option<bool>,
    pub uninstaller: Option<String>,
    pub marking: Marking,
    pub locked: Option<Locked>,
}

impl Application {
    pub(crate) fn new(source: Source, name: String) -> Self {
        Self {
            source,
            name,
            name_in_information: None,
            version: None,
            publisher: None,
            identifiers: Vec::new(),
            place: None,
            size: Size::Unknown,
            last_used: None,
            installed_by_hand: None,
            uninstaller: None,
            marking: Marking::Ordinary,
            locked: None,
        }
    }

    pub fn measure(&mut self, walker: &Walker, cancel: &CancelToken) {
        let is_a_folder_of_its_own = matches!(self.source, Source::Bundle | Source::Cask);
        if let Some(place) = self.place.as_deref().filter(|_| is_a_folder_of_its_own) {
            self.size = walker.measure(place, cancel).size;
        }
    }
}
