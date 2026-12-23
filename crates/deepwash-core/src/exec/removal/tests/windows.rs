use std::fs;
use std::path::Path;
use std::process::Command;

use super::fixtures::{Project, exists};
use crate::exec::removal::race::{Step, interfere};
use crate::exec::removal::remove_path;
use crate::model::Method;

fn create_junction(link: &Path, target: &Path) {
    let status = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([link, target])
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn a_junction_inside_goes_and_its_target_stays() {
    let project = Project::new();
    let precious = project.home.create_file("precious/file");
    create_junction(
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
    create_junction(&junction, precious.parent().unwrap());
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
fn a_parent_cannot_be_swapped_while_the_item_is_being_removed() {
    let project = Project::new();
    let precious = project.home.create_file("precious/target/debug/app");
    let parent = project.home.path("projects/app");
    let outside = project.home.path("precious");
    let cleared = project.clear_target();
    let (outcome, happened) = interfere(
        move |step| {
            if step == Step::EnteringSubfolder
                && fs::rename(&parent, parent.with_file_name("moved-away")).is_ok()
            {
                create_junction(&parent, &outside);
            }
        },
        || remove_path(cleared),
    );
    assert!(happened.contains(&Step::EnteringSubfolder));
    outcome.unwrap();
    assert!(exists(&precious));
}

#[test]
fn a_subfolder_replaced_by_a_junction_loses_the_junction_only() {
    let project = Project::new();
    let precious = project.home.create_file("precious/app");
    let outside = precious.parent().unwrap().to_path_buf();
    let kept = project.home.create_folder("projects/app/kept");
    let (target, moved) = (project.target.clone(), kept.clone());
    let cleared = project.clear_target();
    let mut has_changed = false;
    let (outcome, _) = interfere(
        move |step| {
            if step == Step::EnteringSubfolder && !has_changed {
                has_changed = true;
                for name in ["debug", "release", "empty"] {
                    fs::rename(target.join(name), moved.join(name)).unwrap();
                    create_junction(&target.join(name), &outside);
                }
            }
        },
        || remove_path(cleared),
    );
    outcome.unwrap();
    assert!(!exists(&project.target));
    assert!(exists(&precious));
    assert!(exists(&kept.join("debug").join("app")));
}
