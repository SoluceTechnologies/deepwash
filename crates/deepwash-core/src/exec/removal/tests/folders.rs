use std::fs;

use super::fixtures::{Project, count_entries, exists};
use crate::exec::removal::remove_path;
use crate::model::Method;

#[test]
fn a_folder_goes_with_everything_inside_and_its_neighbours_stay() {
    let project = Project::new();
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    project.assert_neighbours_are_intact();
}

#[test]
fn an_empty_folder_goes() {
    let project = Project::new();
    let folder = project.home.create_folder("projects/app/build");
    remove_path(project.clear(&folder, Method::Delete)).unwrap();
    assert!(!exists(&folder));
    project.assert_neighbours_are_intact();
}

#[test]
fn a_file_goes_and_the_other_files_of_its_folder_stay() {
    let project = Project::new();
    let file = project.home.create_file("downloads/setup.pkg");
    let other = project.home.create_file("downloads/setup.pkg.txt");
    remove_path(project.clear(&file, Method::Delete)).unwrap();
    assert!(!exists(&file));
    assert!(exists(&other));
}

#[test]
fn emptying_a_folder_keeps_the_folder_itself() {
    let project = Project::new();
    remove_path(project.clear(&project.target, Method::EmptyContents)).unwrap();
    assert!(project.target.is_dir());
    assert_eq!(count_entries(&project.target), 0);
    project.assert_neighbours_are_intact();
}

#[test]
fn a_hard_linked_file_keeps_its_other_name_and_content() {
    let project = Project::new();
    let outside = project.home.create_file("store/package");
    fs::hard_link(&outside, project.target.join("debug/package")).unwrap();
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    assert_eq!(fs::read_to_string(outside).unwrap(), "content");
}

#[test]
fn read_only_files_do_not_stop_the_removal_and_stay_read_only_elsewhere() {
    let project = Project::new();
    let outside = project.home.create_file("store/package");
    let mut permissions = fs::metadata(&outside).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&outside, permissions).unwrap();
    fs::hard_link(&outside, project.target.join("debug/package")).unwrap();
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    assert!(fs::metadata(&outside).unwrap().permissions().readonly());
}

#[test]
fn a_folder_with_many_entries_goes_completely() {
    let project = Project::new();
    for index in 0..5_000 {
        fs::write(project.target.join(format!("file-{index}")), "").unwrap();
    }
    for index in 0..500 {
        fs::create_dir(project.target.join(format!("folder-{index}"))).unwrap();
    }
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
}

#[cfg(target_os = "linux")]
#[test]
fn name_with_invalid_unicode_is_removed() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let project = Project::new();
    let odd_name = OsStr::from_bytes(b"caf\xe9 \xff\xfe");
    let folder = project.home.path("projects/app").join(odd_name);
    fs::create_dir_all(folder.join(odd_name)).unwrap();
    fs::write(folder.join(odd_name).join(odd_name), "").unwrap();
    remove_path(project.clear(&folder, Method::Delete)).unwrap();
    assert!(!exists(&folder));
    project.assert_neighbours_are_intact();
}
