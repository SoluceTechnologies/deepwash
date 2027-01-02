#![cfg(target_os = "linux")]
#![allow(
    clippy::disallowed_methods,
    reason = "asks the package managers of a throwaway machine what is installed"
)]

mod installed;
mod removal;
mod throwaway;
mod watched;

use std::collections::BTreeSet;

use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, Risk, State};

use installed::{PackageManager, leave_out_architecture};
use removal::{Computer, describe};
use throwaway::{Role, find_role};
use watched::{list_what_a_question_could_write, list_what_differs};

const LAST_LINE: &str = "THE REAL REMOVAL WAS CHECKED TO THE END";

#[test]
fn a_real_application_goes_with_what_was_shown_and_nothing_else() {
    let Some(role) = find_role() else {
        return;
    };
    let manager = PackageManager::of(&role.application);
    let computer = Computer::open();
    let before = manager.list_packages();
    let marks = manager.list_marks();
    let written = list_what_a_question_could_write();
    let plan = computer.scan();
    let after_the_question = list_what_a_question_could_write();
    let differing = list_what_differs(&written, &after_the_question);
    assert!(differing.is_empty(), "a question wrote: {differing:#?}");
    assert_eq!(manager.list_packages(), before);
    let item = plan.items.iter().find(|item| item.id == role.application);
    let item = item.unwrap_or_else(|| {
        let ids: Vec<&str> = plan.items.iter().map(|item| item.id.as_str()).collect();
        panic!("no {} in {ids:?}: {:?}", role.application, plan.notes)
    });
    println!("{}", describe(item));
    if role.is_refused {
        assert!(matches!(item.state, State::Skipped(_)), "{:?}", item.state);
    } else {
        check_item(item, &role);
        let outcome = computer.remove(&plan, &item.id);
        assert_eq!(outcome, Outcome::Removed);
        check_what_went(item, &before, &manager.list_packages(), &role);
        check_marks(&marks, &manager);
    }
    println!("\n{LAST_LINE}");
}

fn check_item(item: &Item, role: &Role) {
    assert_eq!(item.state, State::Available, "{}", item.id);
    assert!(!item.preselected);
    let goes = list_shown(item);
    for needing in &role.goes_too {
        assert!(goes.contains(needing), "{needing} is not in {goes:?}");
    }
    let takes_another_one = !role.goes_too.is_empty();
    assert!(!takes_another_one || item.risk == Risk::Data);
}

fn check_what_went(item: &Item, before: &BTreeSet<String>, after: &BTreeSet<String>, role: &Role) {
    let went: BTreeSet<String> = before
        .difference(after)
        .map(|package| leave_out_architecture(package))
        .collect();
    assert_eq!(went, list_shown(item), "what went is not what was shown");
    let came: Vec<&String> = after.difference(before).collect();
    assert!(came.is_empty(), "{came:?} came meanwhile");
    for neighbour in &role.stays {
        let mut left = after.iter().map(|package| leave_out_architecture(package));
        assert!(left.any(|package| package == *neighbour), "{neighbour}");
    }
}

fn check_marks(before: &BTreeSet<String>, manager: &PackageManager) {
    let installed = manager.list_packages();
    let installed: BTreeSet<String> = installed
        .iter()
        .map(|package| leave_out_architecture(package))
        .collect();
    let kept = before
        .iter()
        .filter(|package| installed.contains(&leave_out_architecture(package)));
    let kept: BTreeSet<String> = kept.cloned().collect();
    assert_eq!(manager.list_marks(), kept, "a mark of apt changed");
}

fn list_shown(item: &Item) -> BTreeSet<String> {
    let packages = item.target.list_packages_that_go().iter();
    let packages = packages.filter(|package| !package.starts_with('/'));
    packages
        .map(|package| leave_out_architecture(package))
        .collect()
}
