use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use super::fixtures::{Sandbox, make_image_item};
use crate::journal::{Journal, JournalError, history};

fn read_mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn make_foreign_file(sandbox: &Sandbox) -> std::path::PathBuf {
    let foreign = sandbox.path("foreign");
    fs::write(&foreign, "not a journal").unwrap();
    fs::set_permissions(&foreign, fs::Permissions::from_mode(0o644)).unwrap();
    foreign
}

#[test]
fn a_journal_file_that_is_a_link_is_refused() {
    for name in ["journal.jsonl", "journal.1.jsonl"] {
        let sandbox = Sandbox::new();
        let run_lock = sandbox.lock();
        let foreign = make_foreign_file(&sandbox);
        fs::create_dir_all(&sandbox.dirs.state).unwrap();
        let link = sandbox.dirs.state.join(name);
        symlink(&foreign, &link).unwrap();

        for result in [
            Journal::open(&sandbox.dirs, &run_lock).map(drop),
            history(&sandbox.dirs).map(drop),
        ] {
            assert!(
                matches!(&result, Err(JournalError::LinkedFile { file }) if *file == link),
                "{name}: {result:?}"
            );
        }
        assert_eq!(fs::read_to_string(&foreign).unwrap(), "not a journal");
        assert_eq!(read_mode(&foreign), 0o644);
    }
}

#[test]
fn a_link_put_in_place_during_a_run_is_refused() {
    let sandbox = Sandbox::new();
    let run_lock = sandbox.lock();
    let foreign = make_foreign_file(&sandbox);
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    sandbox.replace_journal_by_a_link(&foreign);

    let result = journal.begin(&make_image_item("a"));

    assert!(matches!(result, Err(JournalError::LinkedFile { .. })));
    assert_eq!(fs::read_to_string(&foreign).unwrap(), "not a journal");
}

#[test]
fn the_rights_of_a_linked_state_folder_are_left_alone() {
    let sandbox = Sandbox::new();
    let shared = sandbox.path("shared");
    fs::create_dir(&shared).unwrap();
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o755)).unwrap();
    symlink(&shared, &sandbox.dirs.state).unwrap();

    let run_lock = sandbox.lock();
    let mut journal = Journal::open(&sandbox.dirs, &run_lock).unwrap();
    journal.begin(&make_image_item("a")).unwrap();

    assert_eq!(read_mode(&shared), 0o755);
    assert_eq!(read_mode(&shared.join("journal.jsonl")), 0o600);
    assert_eq!(sandbox.history().runs.len(), 1);
}
