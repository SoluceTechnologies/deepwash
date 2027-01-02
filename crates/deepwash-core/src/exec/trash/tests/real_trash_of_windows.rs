use std::fs::{self, File};
use std::process::Command;
use std::sync::Arc;

use super::real_trash::{RealTrash, take_back};
use crate::exec::owner::run_owner_command;
use crate::exec::removal::race::{Step, interfere};
use crate::exec::trash::TrashError;
use crate::exec::{OwnerFolders, OwnerTools};
use crate::model::{CancelToken, OwnerCommand, Tool};
use crate::platform::{Dirs, Mounts, measure_recycle_bin, resolve_path};
use crate::safety::tests::fixtures::{AgreeingGuard, GateOptions, describe_command};
use crate::safety::{Refusal, System};
use crate::scan::Walker;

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

#[test]
fn the_recycle_bin_is_offered_with_its_size_and_emptied_only_as_it_was_shown() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let dirs = Dirs::from_env().unwrap();
    let folders = OwnerFolders {
        home: &dirs.home,
        local_data: &dirs.home,
    };
    let tools = OwnerTools::of_this_computer();
    let offer = || {
        let cancel = CancelToken::new();
        tools.offer(OwnerCommand::RecycleBin, System::Windows, &folders, &cancel)
    };
    let first = real.take(&real.create_file()).unwrap();
    let shown = offer().unwrap().remove(0);
    assert!(shown.known_size.unwrap().known_bytes() >= 7);
    let gate = real.home.build_gate(GateOptions::default());
    let gate = gate.with_guard(Tool::Clean, Arc::new(AgreeingGuard));
    let walker = Walker::new(Some(1), Arc::new(Mounts::load().unwrap())).unwrap();
    let run = |target| {
        let cleared = gate.check_owner(&describe_command(target)).unwrap();
        run_owner_command(cleared, &tools, &walker)
    };
    let second = real.take(&real.create_file()).unwrap();
    assert!(run(shown.target.clone()).is_err());
    assert!(first.exists() && second.exists());
    take_back(&second);
    let freed = run(offer().unwrap().remove(0).target).unwrap();
    assert!(freed.known_bytes() >= 7);
    assert!(!first.exists());
    let disk = real.trash.find_place().unwrap().parent().unwrap();
    assert_eq!(measure_recycle_bin(disk).unwrap().items, 0);
}
