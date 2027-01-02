use std::path::Path;

use super::fixtures::{locate_usual_dirs, plan_protection};
use crate::model::Method;
use crate::safety::protected::ProtectedPaths;
use crate::safety::system::System;

const HOME: &str = "/Users/me";
const SYSTEMS: [(System, &str); 3] = [
    (System::Linux, "/home/me"),
    (System::MacOs, HOME),
    (System::Windows, r"C:\Users\me"),
];

fn is_open(protection: &ProtectedPaths, path: &str, method: Method) -> bool {
    protection.check_path_for(Path::new(path), method).is_ok()
}

#[test]
fn only_the_trash_of_this_account_may_be_emptied() {
    let mut protection = plan_protection(System::MacOs, HOME);
    let entries = [".Trash", "Documents", ".zshrc"];
    protection.add_home_entries(entries.map(|name| Path::new(HOME).join(name)).into());
    assert!(is_open(
        &protection,
        "/Users/me/.Trash",
        Method::EmptyContents
    ));
    for path in [
        "/Users/me",
        "/Users/me/Documents",
        "/Users/me/.trash",
        "/Users/me/.Trash2",
        "/Users/ME/.Trash",
        "/Users/other/.Trash",
        "/Users/Shared/.Trash",
        "/System/Volumes/Data/Users/me/.Trash",
        "/private/var/root/.Trash",
        "/Users/me/.Trash/.ssh",
    ] {
        assert!(!is_open(&protection, path, Method::EmptyContents), "{path}");
    }
    for method in [Method::Delete, Method::Trash] {
        assert!(!is_open(&protection, "/Users/me/.Trash", method));
    }
}

#[test]
fn a_method_opens_nothing_on_the_other_systems() {
    for (system, home) in SYSTEMS {
        let protection = plan_protection(system, home);
        for name in [".Trash", "Documents", ".Trashes"] {
            let path = format!("{home}/{name}");
            let is_the_exception = system == System::MacOs && name == ".Trash";
            let found = is_open(&protection, &path, Method::EmptyContents);
            assert_eq!(found, is_the_exception, "{path}");
        }
    }
}

#[test]
fn a_home_named_by_a_variable_opens_no_other_trash() {
    let dirs = locate_usual_dirs(System::MacOs, "/Users/other");
    let account_home = Some(Path::new(HOME));
    let protection = ProtectedPaths::plan(System::MacOs, &dirs, account_home, &|_| None);
    let empty = |path| is_open(&protection, path, Method::EmptyContents);
    assert!(empty("/Users/me/.Trash"));
    assert!(!empty("/Users/other/.Trash"));
}

#[test]
fn a_folder_that_holds_secrets_stays_protected_under_the_name_of_the_trash() {
    let dirs = locate_usual_dirs(System::MacOs, HOME);
    for moved_to in ["/Users/me/.Trash", "/Users/me/.Trash/inside"] {
        let variables = |name: &str| (name == "GNUPGHOME").then(|| moved_to.into());
        let account_home = Some(Path::new(HOME));
        let protection = ProtectedPaths::plan(System::MacOs, &dirs, account_home, &variables);
        let trash = "/Users/me/.Trash";
        assert!(!is_open(&protection, trash, Method::EmptyContents));
    }
}
