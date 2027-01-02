use std::fs::{self, File};
use std::process::Command;

use super::real_trash::RealTrash;
use crate::exec::removal::race::{Step, interfere};
use crate::exec::trash::TrashError;
use crate::platform::resolve_path;
use crate::safety::Refusal;

const FOLDER_NAME: &str = "a-folder-with-a-name";
const LARGER_THAN_ANY_RECYCLE_BIN: u64 = 8 << 40;

#[test]
fn a_file_that_the_recycle_bin_would_destroy_is_refused() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let file = real.create_file();
    let marked = Command::new("fsutil")
        .args(["sparse", "setflag"])
        .arg(&file)
        .status()
        .unwrap();
    assert!(marked.success());
    let opened = File::options().write(true).open(&file).unwrap();
    opened.set_len(LARGER_THAN_ANY_RECYCLE_BIN).unwrap();
    drop(opened);
    let error = real.take(&file).unwrap_err();
    assert!(matches!(error, TrashError::NotAccepted { .. }), "{error}");
    assert_eq!(
        fs::metadata(&file).unwrap().len(),
        LARGER_THAN_ANY_RECYCLE_BIN
    );
}

#[test]
fn a_path_that_the_shell_cannot_read_is_refused() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let mut folder = fs::canonicalize(real.home.path("")).unwrap();
    folder.extend([FOLDER_NAME; 20]);
    fs::create_dir_all(&folder).unwrap();
    let file = resolve_path(&folder).unwrap().join("file");
    fs::write(&file, "content").unwrap();
    let error = real.take(&file);
    let error = error.unwrap_err();
    assert!(matches!(error, TrashError::NotAccepted { .. }), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "content");
}

#[test]
fn a_file_swapped_before_windows_looks_at_it_stays() {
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
    assert!(
        matches!(error, TrashError::Refused(Refusal::Replaced { .. })),
        "{error}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "the only copy");
}
