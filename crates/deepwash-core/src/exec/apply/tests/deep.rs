use super::fixtures::Workshop;
use crate::exec::removal::tests::fixtures::{Nesting, create_nested_folders};
use crate::journal::Outcome;

#[test]
fn thousands_of_nested_folders_go_through_the_whole_run() {
    let workshop = Workshop::with_projects(&["app"]);
    create_nested_folders(&workshop.target("app"), &Nesting::very_deep());
    let applied = workshop.apply_everything();
    assert_eq!(*applied.outcome("app"), Outcome::Removed);
    assert!(!workshop.target("app").exists());
}

#[test]
fn a_protected_name_beyond_the_longest_path_of_the_system_is_found() {
    let workshop = Workshop::with_projects(&["app"]);
    let target = workshop.target("app");
    let nesting = Nesting {
        levels: 30,
        name: "d".repeat(200),
        deepest_file: "wallet.kdbx",
    };
    create_nested_folders(&target, &nesting);
    let applied = workshop.apply_everything();
    let reason = applied.explain_skip("app");
    assert!(reason.contains("wallet.kdbx"), "{reason}");
    assert!(target.join("debug/app").exists());
}
