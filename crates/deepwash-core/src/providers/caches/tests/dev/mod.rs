mod ai;
mod credentials;
mod editors;
mod languages;
mod logs;
mod neighbours;
mod programs;
mod running;
mod tools;
mod variables;

use crate::providers::caches::tests::fixtures::Workshop;
use crate::rules::RuleBook;
use crate::safety::System;

pub const SYSTEMS: [System; 3] = [System::Linux, System::MacOs, System::Windows];
const LINUX_AND_MACOS: [System; 2] = [System::Linux, System::MacOs];

pub struct Folder {
    pub caches: &'static [&'static str],
    pub stays: &'static [&'static str],
}

pub fn open_home(system: System) -> Workshop {
    let book = RuleBook::load().unwrap_or_else(|error| panic!("{error}"));
    Workshop::with_book(book, system)
}

pub fn check_each(systems: &[System], folders: &[Folder]) {
    for system in systems {
        for folder in folders {
            check_that_only_the_caches_go(*system, folder);
        }
    }
}

fn check_that_only_the_caches_go(system: System, folder: &Folder) {
    let home = open_home(system);
    for file in folder.stays {
        home.write(file);
    }
    for cache in folder.caches {
        home.write(&format!("{cache}/entry"));
    }
    let mut expected = folder.caches.to_vec();
    expected.sort_unstable();
    assert_eq!(home.list_found(), expected, "{system:?}");
}
