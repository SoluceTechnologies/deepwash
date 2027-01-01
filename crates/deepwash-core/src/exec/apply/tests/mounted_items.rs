use super::fixtures::Workshop;
use crate::journal::Outcome;
use crate::model::{Item, Selection, State};
use crate::platform::questions::WatchedPlace;

fn add_disk(workshop: &mut Workshop, place: &str) -> WatchedPlace {
    let disk = workshop.home.create_folder(place);
    workshop.home.create_file(&format!("{place}/precious"));
    workshop.add_item(Item {
        id: "disk".into(),
        state: State::Skipped("it is mounted".into()),
        ..workshop.home.describe(&disk)
    });
    workshop.mounted.push(disk.clone());
    WatchedPlace::start(&disk)
}

#[test]
fn a_listed_mount_is_never_asked_when_another_item_goes() {
    let mut workshop = Workshop::with_projects(&["app"]);
    let watched = add_disk(&mut workshop, "projects/other/target");
    let applied = workshop.apply_everything();
    watched.assert_never_asked();
    assert_eq!(*applied.outcome("app"), Outcome::Removed);
    assert!(workshop.target("other").join("precious").exists());
}

#[test]
fn a_listed_mount_keeps_the_folder_around_it_and_is_never_asked() {
    let mut workshop = Workshop::with_projects(&["app"]);
    let mut selection = Selection::default();
    selection.select_all(&workshop.plan);
    let watched = add_disk(&mut workshop, "projects/app/target/disk");
    let applied = workshop.apply_selection(&selection, None, |_| {});
    watched.assert_never_asked();
    let reason = applied.explain_skip("app");
    assert!(reason.contains("'disk', which is not selected"), "{reason}");
    assert!(workshop.target("app").join("disk/precious").exists());
}

#[cfg(unix)]
#[test]
fn an_excluded_mount_that_left_the_plan_keeps_the_folder_around_it() {
    let mut workshop = Workshop::new();
    let target = workshop.home.create_folder("projects/app/target");
    let link = workshop.home.path("projects/alias");
    std::os::unix::fs::symlink(target.parent().unwrap(), &link).unwrap();
    workshop.add_folder("app", &link.join("target"));
    let watched = add_disk(&mut workshop, "projects/app/target/disk");
    let mut selection = Selection::default();
    let excluded = ["disk".to_string()];
    selection
        .apply_flags(&workshop.plan, &[], &excluded)
        .unwrap();
    workshop.plan.items.retain(|item| item.id != "disk");
    selection.select_all(&workshop.plan);
    let applied = workshop.apply_selection(&selection, None, |_| {});
    watched.assert_never_asked();
    let reason = applied.explain_skip("app");
    assert!(reason.contains("'disk', which is excluded"), "{reason}");
    assert!(target.join("disk/precious").exists());
}
