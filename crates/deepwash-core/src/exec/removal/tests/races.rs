use std::fs;

use super::fixtures::{Project, exists};
use super::interference::{Precious, link_folder, remove_with_interference, replace_by_link};
use crate::exec::removal::race::Step;
use crate::exec::removal::{RemovalError, remove_path};
use crate::model::Method;
use crate::safety::Refusal;

#[test]
fn an_item_replaced_by_a_link_is_refused() {
    for method in [Method::Delete, Method::EmptyContents] {
        let project = Project::new();
        let precious = Precious::create(&project);
        let (target, outside) = (project.target.clone(), precious.folder.join("target"));
        let outcome = remove_with_interference(&project, method, Step::OpeningItem, move || {
            replace_by_link(&target, &outside);
        });
        assert!(matches!(
            outcome,
            Err(RemovalError::Refused(Refusal::Replaced { .. }))
        ));
        precious.assert_is_intact();
        assert!(exists(&project.target));
        assert!(exists(
            &project.home.path("projects/app/moved-away/debug/app")
        ));
    }
}

#[test]
fn an_item_replaced_by_another_folder_is_refused() {
    let project = Project::new();
    let precious = Precious::create(&project);
    let (target, outside) = (project.target.clone(), precious.folder.join("target"));
    let outcome =
        remove_with_interference(&project, Method::Delete, Step::OpeningItem, move || {
            fs::rename(&target, target.with_file_name("moved-away")).unwrap();
            fs::rename(&outside, &target).unwrap();
        });
    assert!(matches!(
        outcome,
        Err(RemovalError::Refused(Refusal::Replaced { .. }))
    ));
    assert!(exists(&project.target.join("debug/precious")));
}

#[test]
fn a_parent_replaced_by_a_link_before_opening_is_refused() {
    let project = Project::new();
    let precious = Precious::create(&project);
    let (parent, outside) = (project.home.path("projects/app"), precious.folder.clone());
    let outcome =
        remove_with_interference(&project, Method::Delete, Step::OpeningItem, move || {
            replace_by_link(&parent, &outside);
        });
    assert!(matches!(
        outcome,
        Err(RemovalError::Refused(Refusal::Replaced { .. }))
    ));
    precious.assert_is_intact();
    assert!(exists(
        &project.home.path("projects/moved-away/target/debug/app")
    ));
}

#[test]
fn a_subfolder_replaced_by_a_link_loses_the_link_only() {
    let project = Project::new();
    let precious = Precious::create(&project);
    let (target, outside) = (project.target.clone(), precious.folder.join("target/debug"));
    let kept = project.home.path("projects/app/kept");
    let kept_too = kept.clone();
    let outcome = remove_with_interference(
        &project,
        Method::Delete,
        Step::EnteringSubfolder,
        move || {
            fs::create_dir(&kept_too).unwrap();
            for name in ["debug", "release", "empty"] {
                fs::rename(target.join(name), kept_too.join(name)).unwrap();
                link_folder(&target.join(name), &outside);
            }
        },
    );
    assert!(outcome.is_ok(), "{outcome:?}");
    precious.assert_is_intact();
    assert!(!exists(&project.target));
    assert!(exists(&kept.join("debug/app")));
}

#[test]
fn entries_that_vanish_during_the_removal_do_not_stop_it() {
    let mut steps = vec![Step::EnteringSubfolder];
    if cfg!(unix) {
        steps.push(Step::LeavingSubfolder);
    }
    for step in steps {
        let project = Project::new();
        let target = project.target.clone();
        let outcome = remove_with_interference(&project, Method::Delete, step, move || {
            for name in ["debug", "release", "empty"] {
                fs::remove_dir_all(target.join(name)).unwrap();
            }
        });
        assert!(outcome.is_ok(), "{step:?} {outcome:?}");
        assert!(!exists(&project.target));
    }
}

#[test]
fn a_file_added_to_a_subfolder_at_the_last_moment_stays_and_is_named() {
    let project = Project::new();
    project
        .home
        .create_file("projects/app/target/removed-first");
    let target = project.target.clone();
    let outcome = remove_with_interference(
        &project,
        Method::Delete,
        Step::LeavingSubfolder,
        move || {
            for name in ["debug/deps", "debug", "release", "empty"] {
                fs::write(target.join(name).join("new"), "just built").unwrap();
            }
        },
    );
    let Err(RemovalError::PartlyRemoved { place, .. }) = outcome else {
        panic!("{outcome:?}");
    };
    assert_ne!(place, project.target);
    assert_eq!(fs::read_to_string(place.join("new")).unwrap(), "just built");
}

#[test]
fn files_added_at_the_last_moment_stay() {
    let project = Project::new();
    let target = project.target.clone();
    let outcome =
        remove_with_interference(&project, Method::Delete, Step::RemovingItem, move || {
            fs::write(target.join("new"), "just built").unwrap();
        });
    assert!(matches!(outcome, Err(RemovalError::PartlyRemoved { .. })));
    assert_eq!(
        fs::read_to_string(project.target.join("new")).unwrap(),
        "just built"
    );
}

#[test]
fn a_file_replaced_by_another_one_is_refused() {
    let project = Project::new();
    let file = project.home.create_file("downloads/setup.pkg");
    let cleared = project.clear(&file, Method::Delete);
    let replacement = project.home.create_file("downloads/letter");
    fs::rename(&replacement, &file).unwrap();
    assert!(matches!(
        remove_path(cleared),
        Err(RemovalError::Refused(Refusal::Replaced { .. }))
    ));
    assert!(exists(&file));
}
