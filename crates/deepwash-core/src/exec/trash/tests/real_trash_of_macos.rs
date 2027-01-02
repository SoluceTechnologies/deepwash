use std::fs;
use std::os::unix::fs::symlink;

use super::real_trash::{RealTrash, take_back};
use crate::exec::removal::race::{Step, interfere};
use crate::exec::trash::TrashError;

#[test]
fn a_link_goes_as_a_link_and_its_target_stays() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let file = real.create_file();
    let link = file.with_extension("link");
    symlink(&file, &link).unwrap();
    let place = real.take(&link).unwrap();
    assert!(fs::symlink_metadata(&place).unwrap().is_symlink());
    assert!(file.exists());
    fs::remove_file(place).unwrap();
}

#[test]
fn a_file_swapped_at_the_last_moment_is_named_and_can_be_taken_back() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let file = real.create_file();
    let cleared = real.clear(&file);
    let letter = real.create_file();
    fs::write(&letter, "the only copy").unwrap();
    let file_too = file.clone();
    let change = move |step| {
        if step == Step::MovingToTrash {
            fs::rename(&letter, &file_too).unwrap();
        }
    };
    let (outcome, _) = interfere(change, || real.trash.take(&cleared));
    let error = outcome.unwrap_err();
    assert!(matches!(error, TrashError::Unclear { .. }), "{error}");
    let trashed = real.trash.find_place().unwrap();
    let trashed = trashed.join(file.file_name().unwrap());
    assert_eq!(fs::read_to_string(&trashed).unwrap(), "the only copy");
    take_back(&trashed);
}
