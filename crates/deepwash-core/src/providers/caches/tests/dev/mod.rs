mod credentials;
mod programs;
mod risks;
mod variables;

use crate::model::Item;
use crate::providers::caches::tests::fixtures::Workshop;
use crate::rules::RuleBook;
use crate::safety::System;

const SYSTEMS: [System; 3] = [System::Linux, System::MacOs, System::Windows];

struct Folder {
    caches: &'static [&'static str],
    stays: &'static [&'static str],
}

fn open_home(system: System) -> Workshop {
    let book = RuleBook::load().unwrap_or_else(|error| panic!("{error}"));
    Workshop::with_book(book, system)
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

fn find_alone(system: System, cache: &str) -> Item {
    let home = open_home(system);
    home.write(&format!("{cache}/entry"));
    home.find(&home.scan(), cache)
}
