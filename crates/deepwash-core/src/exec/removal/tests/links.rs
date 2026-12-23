use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;

use super::fixtures::{Project, exists};
use crate::exec::removal::remove_path;
use crate::model::Method;

#[test]
fn symlink_inside_is_unlinked_and_target_survives() {
    let project = Project::new();
    let folder = project.home.create_file("photos/2024/first.jpg");
    let folder = folder.parent().unwrap();
    let file = project.home.create_file("documents/letter");
    symlink(folder, project.target.join("debug/folder-link")).unwrap();
    symlink(&file, project.target.join("debug/file-link")).unwrap();
    symlink("../../src", project.target.join("debug/relative-link")).unwrap();
    symlink("/nowhere/at/all", project.target.join("debug/dangling")).unwrap();
    symlink("..", project.target.join("debug/loop")).unwrap();
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    assert!(exists(&folder.join("first.jpg")));
    assert!(exists(&file));
    project.assert_neighbours_are_intact();
}

#[test]
fn an_item_that_is_a_link_goes_and_its_target_stays() {
    let project = Project::new();
    let data = project.home.create_file("data/output/file");
    let link = project.home.path("projects/app/build");
    symlink(data.parent().unwrap(), &link).unwrap();
    remove_path(project.clear(&link, Method::Delete)).unwrap();
    assert!(!exists(&link));
    assert!(exists(&data));
}

#[test]
fn a_socket_and_a_pipe_inside_do_not_block_the_removal() {
    let project = Project::new();
    let short_path = project.home.path("s");
    let _listener = UnixListener::bind(&short_path).unwrap();
    fs::rename(short_path, project.target.join("socket")).unwrap();
    #[cfg(target_os = "linux")]
    rustix::fs::mknodat(
        rustix::fs::CWD,
        project.target.join("pipe"),
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::RUSR,
        0,
    )
    .unwrap();
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
}

#[test]
fn a_link_to_the_item_is_left_alone() {
    let project = Project::new();
    let link = project.home.path("projects/app/current");
    symlink(&project.target, &link).unwrap();
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
}
