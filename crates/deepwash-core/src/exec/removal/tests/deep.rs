use std::fs::{self, File};
use std::path::Path;

use super::fixtures::{Project, exists};

const LEVELS: usize = 5_000;

#[cfg(unix)]
fn create_nested_folders(start: &Path) {
    use rustix::fs::{Mode, OFlags, mkdirat, openat};

    let mut folder = File::open(start).unwrap();
    for _ in 0..LEVELS {
        mkdirat(&folder, "d", Mode::RWXU).unwrap();
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
        folder = openat(&folder, "d", flags, Mode::empty()).unwrap().into();
        drop(openat(
            &folder,
            "file",
            OFlags::CREATE | OFlags::WRONLY,
            Mode::RUSR,
        ));
    }
}

#[cfg(windows)]
fn create_nested_folders(start: &Path) {
    let mut folder = fs::canonicalize(start).unwrap();
    for _ in 0..LEVELS {
        folder.push("d");
        fs::create_dir(&folder).unwrap();
        File::create(folder.join("file")).unwrap();
    }
}

#[test]
fn thousands_of_nested_folders_go_without_exhausting_the_stack_or_the_open_files() {
    let project = Project::new();
    create_nested_folders(&project.target);
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    project.assert_neighbours_are_intact();
    assert!(fs::exists(project.home.path("projects/app/src")).unwrap());
}
