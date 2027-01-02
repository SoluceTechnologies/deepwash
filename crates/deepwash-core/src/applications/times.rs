use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::Installed;
use crate::scan::locking::lock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSpent {
    pub what: String,
    pub time: Duration,
}

type Tell = Box<dyn Fn(&Installed) + Send + Sync>;

#[derive(Default)]
pub(crate) struct Times {
    spent: Mutex<Vec<TimeSpent>>,
    at_work: Mutex<Vec<String>>,
    tell: Option<Tell>,
}

impl Times {
    pub fn telling(tell: impl Fn(&Installed) + Send + Sync + 'static) -> Self {
        Self {
            tell: Some(Box::new(tell)),
            ..Self::default()
        }
    }

    pub fn measure<Answer>(&self, what: &str, work: impl FnOnce() -> Answer) -> Answer {
        let started = Instant::now();
        lock(&self.at_work).push(what.into());
        let answer = work();
        let mut at_work = lock(&self.at_work);
        if let Some(place) = at_work.iter().position(|known| known == what) {
            at_work.remove(place);
        }
        drop(at_work);
        lock(&self.spent).push(TimeSpent {
            what: what.into(),
            time: started.elapsed(),
        });
        answer
    }

    pub fn measure_source(&self, what: &str, list: impl FnOnce() -> Installed) -> Installed {
        let installed = self.measure(what, list);
        if let Some(tell) = &self.tell {
            tell(&installed);
        }
        installed
    }

    pub fn list_sources_at_work(&self) -> Vec<&'static str> {
        let at_work = lock(&self.at_work);
        let named = NAMES_OF_SOURCES.iter();
        let named = named.filter(|(what, _)| at_work.iter().any(|known| known == what));
        named.map(|(_, name)| *name).collect()
    }

    pub fn take(&self) -> Vec<TimeSpent> {
        std::mem::take(&mut lock(&self.spent))
    }
}

pub(super) const NEEDED: &str = "what the system needs";

const NAMES_OF_SOURCES: [(&str, &str); 12] = [
    (NEEDED, "what this system needs"),
    ("debian", "the packages of apt"),
    ("rpm", "the packages of rpm"),
    ("pacman", "the packages of pacman"),
    ("snap", "Snap"),
    ("flatpak", "Flatpak"),
    ("appimage", "AppImages"),
    ("bundles", "the Applications folders"),
    ("casks", "Homebrew"),
    ("last uses", "the dates of last use"),
    ("registry", "the registry"),
    ("store", "the Microsoft Store"),
];
