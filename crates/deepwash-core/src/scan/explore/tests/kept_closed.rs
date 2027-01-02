use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle,
};

use super::fixtures::{explore_with, start_walker_beside};
use crate::model::CancelToken;
use crate::platform::metadata;
use crate::scan::FolderState;
use crate::scan::tests::fixtures::write_file;

const NOBODY_ELSE: u32 = 0;
const BYTES: usize = 2_000_000;
const PATIENCE: Duration = Duration::from_secs(2);
const PAUSE: Duration = Duration::from_millis(20);

fn open_for_nobody_else(file: &Path) -> File {
    let started = Instant::now();
    loop {
        let opened = OpenOptions::new()
            .access_mode(DELETE.0)
            .share_mode(NOBODY_ELSE)
            .open(file);
        match opened {
            Ok(opened) => return opened,
            Err(error) => assert!(started.elapsed() < PATIENCE, "{error}"),
        }
        thread::sleep(PAUSE);
    }
}

fn refuse_every_opening(opened: &File) {
    let when_closed = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    unsafe {
        SetFileInformationByHandle(
            HANDLE(opened.as_raw_handle()),
            FileDispositionInfo,
            (&raw const when_closed).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
    .unwrap();
}

fn assert_counted_beside_a_mount(root: &Path) {
    let walker = start_walker_beside(&[(&root.join("disk"), false)]);
    let (tree, explored) = explore_with(&walker, root);
    let measured = walker.measure(root, &CancelToken::new());

    let whole = tree.read(tree.root());
    assert_eq!((whole.state, whole.files), (FolderState::Read, 1));
    assert!(whole.size.known_bytes() >= BYTES as u64, "{whole:?}");
    assert_eq!(whole.size.known_bytes(), measured.size.known_bytes());
    assert!(explored.is_complete);
    assert_eq!(explored.largest.len(), 1);
}

#[test]
fn a_file_that_the_system_refuses_to_open_is_counted_beside_a_mount() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("file");
    write_file(&file, BYTES);
    write_file(&sandbox.path().join("disk/file"), BYTES);
    let held = open_for_nobody_else(&file);
    refuse_every_opening(&held);

    assert!(metadata(&file).is_err());
    assert_counted_beside_a_mount(sandbox.path());
}
