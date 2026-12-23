use std::fs;
use std::path::Path;

use super::fixtures::{Project, exists};
use super::interference::remove_with_interference;
use crate::exec::removal::RemovalError;
use crate::exec::removal::race::Step;
use crate::model::Method;

#[test]
fn a_protected_name_that_appears_after_the_inspection_stops_the_removal() {
    let project = Project::new();
    let key = project.target.join(".ssh/key");
    let new_key = key.clone();
    let outcome =
        remove_with_interference(&project, Method::Delete, Step::OpeningItem, move || {
            create_key(&new_key);
        });
    assert!(
        matches!(&outcome, Err(RemovalError::NotRemoved { place, .. }) if place.ends_with(".ssh")),
        "{outcome:?}"
    );
    assert!(exists(&key));
    assert!(exists(&project.target.join("debug/app")));
}

#[test]
fn a_protected_name_that_appears_in_a_subfolder_stays() {
    let project = Project::new();
    let target = project.target.clone();
    let outcome = remove_with_interference(
        &project,
        Method::Delete,
        Step::EnteringSubfolder,
        move || {
            for name in ["debug", "release", "empty"] {
                create_key(&target.join(name).join(".ssh/key"));
            }
        },
    );
    let message = outcome.unwrap_err().to_string();
    assert!(message.contains("never removes"), "{message}");
    for name in ["debug", "release", "empty"] {
        assert!(exists(&project.target.join(name).join(".ssh/key")));
    }
}

fn create_key(key: &Path) {
    fs::create_dir_all(key.parent().unwrap()).unwrap();
    fs::write(key, "content").unwrap();
}
