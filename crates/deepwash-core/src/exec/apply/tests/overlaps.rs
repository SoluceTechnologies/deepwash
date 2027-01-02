use super::fixtures::{Applied, Workshop};
use crate::journal::Outcome;
use crate::model::Selection;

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

fn tick_both_then(change: impl FnOnce(&mut Workshop)) -> (Workshop, Applied) {
    let mut workshop = Workshop::with_projects(&["app"]);
    let nested = workshop.home.create_file("projects/app/target/inner/file");
    workshop.add_folder("inner", nested.parent().unwrap());
    let mut selection = Selection::default();
    selection.select_all(&workshop.plan);
    change(&mut workshop);
    let applied = workshop.apply_selection(&selection, None, |_| {});
    (workshop, applied)
}

#[test]
fn an_item_that_holds_an_unticked_one_is_refused_even_when_the_selection_holds_it() {
    let changes: [fn(&mut Workshop); 2] = [
        |workshop| workshop.plan.hide_items(|item| item.id == "inner"),
        |workshop| {
            let late = workshop.home.create_file("projects/app/target/late/file");
            workshop.add_folder("late", late.parent().unwrap());
        },
    ];
    for (change, name) in changes.into_iter().zip(["inner", "late"]) {
        let (workshop, applied) = tick_both_then(change);
        let reason = applied.explain_skip("app");
        assert!(reason.contains(name), "{reason}");
        assert!(reason.contains("which is not selected"), "{reason}");
        assert!(workshop.target("app").join(name).join("file").exists());
        assert!(!applied.list_started().contains(&"app"));
    }
}

#[test]
fn the_ticked_item_inside_a_refused_one_is_still_removed() {
    let (workshop, applied) = tick_both_then(|workshop| {
        let late = workshop.home.create_file("projects/app/target/late/file");
        workshop.add_folder("late", late.parent().unwrap());
    });
    assert_eq!(*applied.outcome("inner"), Outcome::Removed);
    assert!(workshop.target("app").join("late").exists());
}

#[cfg(unix)]
#[test]
fn an_unticked_item_reached_through_a_link_keeps_the_folder_that_holds_it() {
    let mut workshop = Workshop::with_projects(&["app"]);
    let mut selection = Selection::default();
    selection.select_all(&workshop.plan);
    workshop.home.create_folder("projects/app/target/nested");
    let link = workshop.home.path("projects/alias");
    std::os::unix::fs::symlink(workshop.home.path("projects/app"), &link).unwrap();
    workshop.add_folder("nested", &link.join("target/nested"));
    let applied = workshop.apply_selection(&selection, None, |_| {});
    assert!(applied.explain_skip("app").contains("nested"));
    assert!(workshop.target("app").exists());
}

fn exclude_outer_then(change: impl FnOnce(&mut Workshop)) -> (Workshop, Applied) {
    let mut workshop = Workshop::with_projects(&["app"]);
    let mut selection = Selection::default();
    let excluded = ["app".to_string()];
    selection
        .apply_flags(&workshop.plan, &[], &excluded)
        .unwrap();
    change(&mut workshop);
    selection.select_all(&workshop.plan);
    let applied = workshop.apply_selection(&selection, None, |_| {});
    (workshop, applied)
}

#[test]
fn an_exclusion_still_covers_a_folder_that_left_the_plan() {
    let (workshop, applied) = exclude_outer_then(|workshop| {
        workshop.plan.items.clear();
        let nested = workshop.home.create_folder("projects/app/target/nested");
        workshop.add_folder("nested", &nested);
    });
    assert_eq!(applied.report.removed, 0);
    assert!(workshop.target("app").join("nested").exists());
}

#[cfg(unix)]
#[test]
fn an_item_reached_through_a_link_is_not_removed_from_an_excluded_folder() {
    let (workshop, applied) = exclude_outer_then(|workshop| {
        workshop.home.create_folder("projects/app/target/nested");
        let link = workshop.home.path("projects/alias");
        std::os::unix::fs::symlink(workshop.home.path("projects/app"), &link).unwrap();
        workshop.add_folder("nested", &link.join("target/nested"));
    });
    assert_eq!(
        applied.explain_skip("nested"),
        "it is inside 'app', which is excluded"
    );
    assert!(workshop.target("app").join("nested").exists());
}

#[cfg(unix)]
#[test]
fn an_exclusion_given_through_a_link_covers_the_real_folder() {
    let mut workshop = Workshop::new();
    let nested = workshop.home.create_folder("projects/app/target/nested");
    let link = workshop.home.path("projects/alias");
    std::os::unix::fs::symlink(workshop.home.path("projects/app"), &link).unwrap();
    workshop.add_folder("outer", &link.join("target"));
    workshop.add_folder("nested", &nested);
    let mut selection = Selection::default();
    let excluded = ["outer".to_string()];
    selection
        .apply_flags(&workshop.plan, &[], &excluded)
        .unwrap();
    selection.select_all(&workshop.plan);
    let applied = workshop.apply_selection(&selection, None, |_| {});
    let reason = applied.explain_skip("nested");
    assert_eq!(reason, "it is inside 'outer', which is excluded");
    assert!(nested.exists());
}

fn exclude_inner_then_forget_it(inner: &str, prepare: impl FnOnce(&Workshop)) -> Applied {
    let mut workshop = Workshop::with_projects(&["app"]);
    let file = workshop.home.create_file("projects/app/target/inner/file");
    prepare(&workshop);
    workshop.add_folder("inner", &workshop.home.path(inner));
    let mut selection = Selection::default();
    let excluded = ["inner".to_string()];
    selection
        .apply_flags(&workshop.plan, &[], &excluded)
        .unwrap();
    workshop.plan.items.retain(|item| item.id != "inner");
    selection.select_all(&workshop.plan);
    let applied = workshop.apply_selection(&selection, None, |_| {});
    assert_eq!(applied.report.removed, 0);
    assert!(file.exists());
    applied
}

#[test]
fn an_excluded_folder_that_left_the_plan_keeps_the_one_around_it() {
    exclude_inner_then_forget_it("projects/app/target/inner", |_| {});
}

#[cfg(unix)]
#[test]
fn an_excluded_folder_behind_a_link_that_left_the_plan_keeps_the_real_one_around_it() {
    let applied = exclude_inner_then_forget_it("projects/alias/target/inner", |workshop| {
        let link = workshop.home.path("projects/alias");
        std::os::unix::fs::symlink(workshop.home.path("projects/app"), &link).unwrap();
    });
    assert_eq!(
        applied.explain_skip("app"),
        "removing it would also remove 'inner', which is excluded"
    );
}
