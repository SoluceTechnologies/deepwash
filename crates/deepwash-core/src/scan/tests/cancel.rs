use std::sync::Mutex;

use tempfile::TempDir;

use super::fixtures::{
    enter, list_folder_names, start_walker, sum_allocated, without_context, write_file,
};
use crate::model::{CancelToken, Size};

#[test]
fn cancelled_measure_enters_no_folder_and_gives_at_least() {
    let sandbox = TempDir::new().unwrap();
    write_file(&sandbox.path().join("nested/file"), 10_000);
    let cancel = CancelToken::new();
    cancel.cancel();

    let measured = start_walker().measure(sandbox.path(), &cancel);

    let folder_itself = sum_allocated(&[sandbox.path()]);
    assert_eq!(measured.size, Size::AtLeast(folder_itself));
    assert_eq!(measured.entries, 0);
    assert_eq!(measured.unreadable_folders, 0);
}

#[test]
fn cancelling_during_discovery_stops_new_folders_from_being_entered() {
    let sandbox = TempDir::new().unwrap();
    for name in ["first/file", "second/file", "third/file"] {
        write_file(&sandbox.path().join(name), 10);
    }
    let cancel = CancelToken::new();
    let visited = Mutex::new(Vec::new());

    start_walker().discover(
        without_context(&[sandbox.path().to_path_buf()]),
        &cancel,
        &|folder, listing, ()| {
            visited.lock().unwrap().push(folder.to_path_buf());
            cancel.cancel();
            enter(list_folder_names(listing))
        },
    );

    assert_eq!(visited.into_inner().unwrap(), [sandbox.path()]);
}
