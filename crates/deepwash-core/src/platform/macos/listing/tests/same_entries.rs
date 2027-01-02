use std::ffi::OsString;
use std::fs::{self, File, Permissions};
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::readings::{compare_everything, compare_unchanged_entries};
use crate::platform::Kind;

const ENTRIES_FILLING_SEVERAL_BUFFERS: u64 = 5000;

fn write_to_disk(path: PathBuf, content: &[u8]) {
    let mut file = File::create(path).unwrap();
    file.write_all(content).unwrap();
    file.sync_all().unwrap();
}

fn create_sparse_file(path: PathBuf, length: u64) {
    File::create(path).unwrap().set_len(length).unwrap();
}

#[test]
fn every_kind_of_entry_is_the_same_as_when_read_alone() {
    let sandbox = TempDir::new().unwrap();
    let path = |name: &str| sandbox.path().join(name);
    write_to_disk(path("empty"), b"");
    write_to_disk(path("small"), b"content");
    write_to_disk(path("large"), &vec![1; 5_000_000]);
    create_sparse_file(path("sparse"), 1_000_000_000);
    fs::hard_link(path("large"), path("second-name")).unwrap();
    write_to_disk(path("two-forks"), b"data");
    write_to_disk(path("two-forks/..namedfork/rsrc"), &vec![1; 100_000]);
    fs::create_dir(path("empty-folder")).unwrap();
    fs::create_dir_all(path("folder/below")).unwrap();
    write_to_disk(path("folder/file"), b"content");
    symlink("large", path("link-to-file")).unwrap();
    symlink("folder", path("link-to-folder")).unwrap();
    symlink("missing", path("link-to-nothing")).unwrap();
    let _listener = UnixListener::bind(path("socket")).unwrap();
    write_to_disk(path("de\u{301}compose\u{301}"), b"content");
    write_to_disk(path("name:with:colons"), b"content");
    write_to_disk(path("read-only"), b"content");
    fs::set_permissions(path("read-only"), Permissions::from_mode(0o400)).unwrap();

    let entries = compare_everything(sandbox.path());

    assert_eq!(entries.len(), 15);
    let kind_of = |name: &str| entries[&OsString::from(name)].kind;
    assert_eq!(kind_of("folder"), Kind::Dir);
    assert_eq!(kind_of("link-to-folder"), Kind::Symlink);
    assert_eq!(kind_of("link-to-nothing"), Kind::Symlink);
    assert_eq!(kind_of("socket"), Kind::Other);
    assert_eq!(kind_of("name:with:colons"), Kind::File);
}

#[test]
fn a_folder_filling_several_buffers_is_the_same_as_when_read_alone() {
    let sandbox = TempDir::new().unwrap();
    for index in 0..ENTRIES_FILLING_SEVERAL_BUFFERS {
        create_sparse_file(sandbox.path().join(format!("file-{index}")), index);
    }
    let entries = compare_everything(sandbox.path());
    assert_eq!(entries.len() as u64, ENTRIES_FILLING_SEVERAL_BUFFERS);
}

#[test]
fn system_folders_are_the_same_as_when_read_alone() {
    for folder in ["/", "/usr/bin", "/System/Library", "/System/Volumes"] {
        let entries = compare_unchanged_entries(Path::new(folder));
        assert!(!entries.is_empty(), "{folder}");
    }
}
