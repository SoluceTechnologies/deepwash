use super::fixtures::Workshop;
use crate::journal::Outcome;

#[test]
fn an_item_inside_another_selected_item_is_skipped_with_that_reason() {
    let mut workshop = Workshop::new();
    let nested = workshop
        .home
        .create_folder("projects/app/target/nested/build");
    workshop.add_folder("nested", &nested);
    workshop.add_project("app");
    let applied = workshop.apply_everything();
    assert_eq!(
        applied.explain_skip("nested"),
        "it is inside 'label of app', which is selected too. See what is reported for that one"
    );
    assert_eq!(*applied.outcome("app"), Outcome::Removed);
    assert_eq!(applied.list_started(), ["app"]);
}

#[test]
fn the_same_folder_listed_twice_is_removed_once() {
    let mut workshop = Workshop::new();
    let target = workshop.add_project("app");
    workshop.add_folder("again", &target);
    let applied = workshop.apply_everything();
    assert_eq!(*applied.outcome("app"), Outcome::Removed);
    assert_eq!(
        applied.explain_skip("again"),
        "it is the same as 'label of app', which is selected too. See what is reported for that one"
    );
}

#[test]
fn a_folder_with_a_similar_name_is_not_inside() {
    let mut workshop = Workshop::with_projects(&["app"]);
    let similar = workshop.home.create_folder("projects/app/target-old");
    workshop.add_folder("similar", &similar);
    assert_eq!(workshop.apply_everything().report.removed, 2);
}

#[cfg(unix)]
#[test]
fn an_item_reached_through_a_link_is_recognised_as_nested() {
    let mut workshop = Workshop::with_projects(&["app"]);
    workshop.home.create_folder("projects/app/target/nested");
    let link = workshop.home.path("projects/alias");
    std::os::unix::fs::symlink(workshop.home.path("projects/app"), &link).unwrap();
    workshop.add_folder("nested", &link.join("target/nested"));
    let applied = workshop.apply_everything();
    assert!(applied.explain_skip("nested").contains("label of app"));
}

#[cfg(unix)]
#[test]
fn a_link_is_not_mistaken_for_the_folder_it_leads_to() {
    let mut workshop = Workshop::with_projects(&["app"]);
    let link = workshop.home.path("projects/app/current");
    std::os::unix::fs::symlink(workshop.target("app"), &link).unwrap();
    workshop.add_folder("link", &link);
    let applied = workshop.apply_everything();
    assert_eq!(applied.report.removed, 2);
    assert!(std::fs::symlink_metadata(&link).is_err());
}

#[test]
fn a_nested_folder_that_waited_for_another_one_is_still_recognised() {
    let mut workshop = Workshop::with_projects(&["app", "first"]);
    let nested = workshop.target("app").join("debug");
    workshop.add_folder("nested", &nested);
    workshop.plan.items[2].blocked_by = vec!["first".into()];
    let applied = workshop.apply_everything();
    let reason = applied.explain_skip("nested");
    assert!(reason.contains("inside 'label of app'"), "{reason}");
}
