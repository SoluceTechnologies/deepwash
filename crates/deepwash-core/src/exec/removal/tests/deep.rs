use std::fs;

use super::fixtures::{Nesting, Project, create_nested_folders, exists};

#[test]
fn thousands_of_nested_folders_go_without_exhausting_the_stack_or_the_open_files() {
    let project = Project::new();
    create_nested_folders(&project.target, &Nesting::very_deep());
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    project.assert_neighbours_are_intact();
    assert!(fs::exists(project.home.path("projects/app/src")).unwrap());
}
