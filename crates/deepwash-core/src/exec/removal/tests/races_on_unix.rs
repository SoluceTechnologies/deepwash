use std::fs;

use super::fixtures::{Project, exists};
use super::interference::{Precious, remove_with_interference, replace_by_link};
use crate::exec::removal::RemovalError;
use crate::exec::removal::race::Step;
use crate::model::Method;

#[test]
fn a_parent_replaced_by_a_link_later_never_leads_outside() {
    for step in [
        Step::EnteringSubfolder,
        Step::LeavingSubfolder,
        Step::RemovingItem,
    ] {
        let project = Project::new();
        let precious = Precious::create(&project);
        let (parent, outside) = (project.home.path("projects/app"), precious.folder.clone());
        let outcome = remove_with_interference(&project, Method::Delete, step, move || {
            replace_by_link(&parent, &outside);
        });
        assert!(outcome.is_ok(), "{step:?} {outcome:?}");
        precious.assert_is_intact();
        assert!(!exists(&project.home.path("projects/moved-away/target")));
        assert!(exists(
            &project.home.path("projects/moved-away/src/main.rs")
        ));
    }
}

#[test]
fn a_subfolder_moved_outside_during_its_removal_stops_it_before_its_new_neighbours() {
    const SUBFOLDERS: [&str; 4] = ["debug/deps", "debug", "release", "empty"];
    let project = Project::new();
    let precious = Precious::create(&project);
    let outside = precious.folder.join("elsewhere");
    let twins = ["deps", "debug", "release", "empty"].map(|name| outside.join(name));
    for twin in &twins {
        fs::create_dir_all(twin).unwrap();
    }
    let target = project.target.clone();
    let outcome = remove_with_interference(
        &project,
        Method::Delete,
        Step::LeavingSubfolder,
        move || {
            for name in SUBFOLDERS {
                let new_name = format!("moved-{}", name.replace('/', "-"));
                fs::rename(target.join(name), outside.join(new_name)).unwrap();
            }
        },
    );
    let message = outcome.unwrap_err().to_string();
    assert!(message.contains("it was moved"), "{message}");
    for twin in twins {
        assert!(twin.is_dir(), "{} is gone", twin.display());
    }
    precious.assert_is_intact();
}

#[test]
fn an_item_replaced_by_a_link_at_the_last_moment_keeps_the_target_of_the_link() {
    let project = Project::new();
    let precious = Precious::create(&project);
    let (target, outside) = (project.target.clone(), precious.folder.join("target"));
    let outcome =
        remove_with_interference(&project, Method::Delete, Step::RemovingItem, move || {
            replace_by_link(&target, &outside);
        });
    assert!(
        matches!(outcome, Err(RemovalError::PartlyRemoved { .. })),
        "{outcome:?}"
    );
    precious.assert_is_intact();
}
