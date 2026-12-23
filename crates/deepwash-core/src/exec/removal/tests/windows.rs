use std::fs;
use std::os::windows::fs::{symlink_dir, symlink_file};

use windows::Win32::Foundation::ERROR_PRIVILEGE_NOT_HELD;

use super::fixtures::{Project, exists};
use super::interference::link_folder;
use crate::exec::removal::remove_path;
use crate::model::Method;
use crate::safety::tests::fixtures::report_not_run;

#[test]
fn a_junction_inside_goes_and_its_target_stays() {
    let project = Project::new();
    let precious = project.home.create_file("precious/file");
    link_folder(
        &project.target.join("debug").join("junction"),
        precious.parent().unwrap(),
    );
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    assert!(exists(&precious));
}

#[test]
fn an_item_that_is_a_junction_goes_and_its_target_stays() {
    let project = Project::new();
    let precious = project.home.create_file("precious/file");
    let junction = project.home.path("projects/app").join("build");
    link_folder(&junction, precious.parent().unwrap());
    remove_path(project.clear(&junction, Method::Delete)).unwrap();
    assert!(!exists(&junction));
    assert!(exists(&precious));
}

#[test]
fn names_ending_with_a_dot_or_a_space_never_stand_for_another_entry() {
    for ending in [".", " "] {
        let project = Project::new();
        let literal = fs::canonicalize(&project.target).unwrap();
        let odd_folder = literal.join(format!("debug{ending}"));
        fs::create_dir(&odd_folder).unwrap();
        fs::write(odd_folder.join(format!("app{ending}")), "").unwrap();
        fs::write(literal.join(format!("file{ending}")), "").unwrap();
        project.remove_target().unwrap();
        assert!(!exists(&project.target));
        project.assert_neighbours_are_intact();
    }
}

#[test]
fn an_item_with_an_odd_twin_leaves_the_twin_alone() {
    let project = Project::new();
    let parent = fs::canonicalize(project.target.parent().unwrap()).unwrap();
    let twin = parent.join("target.");
    fs::create_dir(&twin).unwrap();
    fs::write(twin.join("file"), "content").unwrap();
    project.remove_target().unwrap();
    assert!(!exists(&parent.join("target")));
    assert_eq!(fs::read_to_string(twin.join("file")).unwrap(), "content");
    fs::remove_file(twin.join("file")).unwrap();
    fs::remove_dir(&twin).unwrap();
}

#[test]
fn symbolic_links_inside_go_and_their_targets_stay() {
    let project = Project::new();
    let file = project.home.create_file("documents/letter");
    let photo = project.home.create_file("photos/first.jpg");
    let inside = |name: &str| project.target.join("debug").join(name);
    let missing_privilege = ERROR_PRIVILEGE_NOT_HELD.0.cast_signed();
    match symlink_file(&file, inside("file-link")) {
        Err(error) if error.raw_os_error() == Some(missing_privilege) => {
            report_not_run("this account cannot create symbolic links");
            return;
        }
        outcome => outcome.unwrap(),
    }
    symlink_dir(photo.parent().unwrap(), inside("folder-link")).unwrap();
    symlink_dir("..", inside("loop")).unwrap();
    symlink_file("nowhere", inside("dangling")).unwrap();
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    assert_eq!(fs::read_to_string(&file).unwrap(), "content");
    assert_eq!(fs::read_to_string(&photo).unwrap(), "content");
}
