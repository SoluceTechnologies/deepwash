use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_SHARE_DELETE, FILE_SHARE_MODE,
    FILE_SHARE_READ, FILE_SHARE_WRITE,
};

use super::fixtures::{Project, count_entries, exists};
use super::interference::{Precious, remove_with_interference};
use crate::exec::removal::race::Step;
use crate::exec::removal::{RemovalError, remove_path};
use crate::model::Method;
use crate::safety::Refusal;

const EXCLUSIVE: FILE_SHARE_MODE = FILE_SHARE_MODE(0);

fn open_as_another_program(file: &Path, sharing: FILE_SHARE_MODE) -> File {
    OpenOptions::new()
        .read(true)
        .share_mode(sharing.0)
        .open(file)
        .unwrap()
}

fn open_folder_as_another_program(folder: &Path) -> File {
    OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(folder)
        .unwrap()
}

#[test]
fn neither_the_item_nor_its_parent_can_be_moved_during_the_removal() {
    for step in [
        Step::EnteringSubfolder,
        Step::LeavingSubfolder,
        Step::RemovingItem,
    ] {
        let project = Project::new();
        let precious = Precious::create(&project);
        let held = [project.target.clone(), project.home.path("projects/app")];
        let outcome = remove_with_interference(&project, Method::Delete, step, move || {
            for folder in held {
                let moved_away = folder.with_file_name("moved-away");
                assert!(fs::rename(&folder, &moved_away).is_err());
                assert!(!moved_away.exists());
            }
        });
        assert!(outcome.is_ok(), "{step:?} {outcome:?}");
        assert!(!exists(&project.target));
        project.assert_neighbours_are_intact();
        precious.assert_is_intact();
    }
}

#[test]
fn a_subfolder_cannot_be_moved_while_it_is_open() {
    let project = Project::new();
    let precious = Precious::create(&project);
    let only = project.home.create_file("projects/app/build/only/file");
    let build = project.home.path("projects/app/build");
    let (only, outside) = (
        only.parent().unwrap().to_path_buf(),
        precious.folder.clone(),
    );
    let project = Project {
        target: build,
        ..project
    };
    let outcome = remove_with_interference(
        &project,
        Method::Delete,
        Step::LeavingSubfolder,
        move || {
            assert!(fs::rename(&only, outside.join("moved-away")).is_err());
            assert!(only.exists());
        },
    );
    assert!(outcome.is_ok(), "{outcome:?}");
    assert!(!exists(&project.target));
    precious.assert_is_intact();
}

#[test]
fn a_file_used_by_another_program_stays_and_is_named() {
    let project = Project::new();
    project
        .home
        .create_file("projects/app/target/removed-first");
    let used = project.target.join("debug").join("deps").join("app.o");
    let _program = open_as_another_program(&used, EXCLUSIVE);
    let outcome = project.remove_target();
    assert!(
        matches!(&outcome, Err(RemovalError::PartlyRemoved { place, .. }) if *place == used),
        "{outcome:?}"
    );
    assert!(exists(&used));
    assert!(!exists(&project.target.join("removed-first")));
    project.assert_neighbours_are_intact();
}

#[test]
fn a_file_that_another_program_lets_go_is_removed_while_it_is_open() {
    let project = Project::new();
    let sharing = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    let mut program = open_as_another_program(&project.target.join("debug").join("app"), sharing);
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    let mut content = String::new();
    program.read_to_string(&mut content).unwrap();
    assert_eq!(content, "content");
}

#[test]
fn a_folder_that_another_program_holds_can_be_emptied_but_not_removed() {
    let project = Project::new();
    let _program = open_folder_as_another_program(&project.target);
    let outcome = project.remove_target();
    assert!(
        matches!(
            outcome,
            Err(RemovalError::Refused(Refusal::Unreadable { .. }))
        ),
        "{outcome:?}"
    );
    assert_eq!(count_entries(&project.target), 3);
    remove_path(project.clear(&project.target, Method::EmptyContents)).unwrap();
    assert_eq!(count_entries(&project.target), 0);
}
