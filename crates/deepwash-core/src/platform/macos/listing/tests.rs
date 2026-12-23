use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File, Permissions};
use std::io;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::UnixListener;
use std::path::Path;

use rustix::fs::{fstat, fstatfs};
use rustix::io::Errno;
use rustix::process::geteuid;
use tempfile::TempDir;

use super::{
    describe_attributes, has_trusted_bulk_listing, is_trusted_filesystem, list_in_bulk,
    open_folder, read_next_entries,
};
use crate::platform::bulk_listing::{BulkOutcome, visit_entries};
use crate::platform::unix::list_one_by_one;
use crate::platform::{DirEntryMeta, Kind, Meta};
use crate::safety::tests::fixtures::report_not_run;

const ENTRIES_FILLING_SEVERAL_BUFFERS: usize = 5000;

type Entries = BTreeMap<OsString, Meta>;

fn collect_readable(
    list: impl FnOnce(&mut dyn FnMut(io::Result<DirEntryMeta>)) -> io::Result<()>,
) -> Entries {
    let mut entries = Entries::new();
    list(&mut |entry| {
        if let Ok(entry) = entry {
            let previous = entries.insert(entry.name, entry.meta);
            assert!(previous.is_none(), "an entry was listed twice");
        }
    })
    .unwrap();
    entries
}

fn read_in_bulk(folder: &Path) -> Entries {
    let folder = open_folder(folder).unwrap();
    collect_readable(|each| {
        assert_eq!(list_in_bulk(&folder, each)?, BulkOutcome::Complete);
        Ok(())
    })
}

fn read_one_by_one(folder: &Path) -> Entries {
    let folder = open_folder(folder).unwrap();
    collect_readable(|each| list_one_by_one(folder, each))
}

fn list_and_compare(folder: &Path) -> Entries {
    let before = read_one_by_one(folder);
    let in_bulk = read_in_bulk(folder);
    let after = read_one_by_one(folder);
    for (name, expected) in &before {
        if after.get(name) == Some(expected) {
            assert_eq!(in_bulk.get(name), Some(expected), "{}", name.display());
        }
    }
    in_bulk
}

#[test]
fn every_kind_of_entry_is_the_same_as_when_read_alone() {
    let sandbox = TempDir::new().unwrap();
    let path = |name: &str| sandbox.path().join(name);
    fs::write(path("empty"), "").unwrap();
    fs::write(path("small"), "content").unwrap();
    fs::write(path("large"), vec![1; 5_000_000]).unwrap();
    File::create(path("sparse"))
        .unwrap()
        .set_len(1_000_000_000)
        .unwrap();
    fs::hard_link(path("large"), path("second-name")).unwrap();
    fs::write(path("two-forks"), "data").unwrap();
    fs::write(path("two-forks/..namedfork/rsrc"), vec![1; 100_000]).unwrap();
    fs::create_dir(path("empty-folder")).unwrap();
    fs::create_dir_all(path("folder/below")).unwrap();
    fs::write(path("folder/file"), "content").unwrap();
    symlink("large", path("link-to-file")).unwrap();
    symlink("folder", path("link-to-folder")).unwrap();
    symlink("missing", path("link-to-nothing")).unwrap();
    let _listener = UnixListener::bind(path("socket")).unwrap();
    fs::write(path("de\u{301}compose\u{301}"), "content").unwrap();
    fs::write(path("read-only"), "content").unwrap();
    fs::set_permissions(path("read-only"), Permissions::from_mode(0o400)).unwrap();
    File::open(path("large")).unwrap().sync_all().unwrap();

    let entries = list_and_compare(sandbox.path());

    assert_eq!(entries.len(), 14);
    let kind_of = |name: &str| entries[&OsString::from(name)].kind;
    assert_eq!(kind_of("folder"), Kind::Dir);
    assert_eq!(kind_of("link-to-folder"), Kind::Symlink);
    assert_eq!(kind_of("link-to-nothing"), Kind::Symlink);
    assert_eq!(kind_of("socket"), Kind::Other);
    assert_eq!(kind_of("small"), Kind::File);
}

#[test]
fn a_folder_filling_several_buffers_is_the_same_as_when_read_alone() {
    let sandbox = TempDir::new().unwrap();
    for index in 0..ENTRIES_FILLING_SEVERAL_BUFFERS {
        fs::write(sandbox.path().join(format!("file-{index}")), "x").unwrap();
    }
    assert_eq!(
        list_and_compare(sandbox.path()).len(),
        ENTRIES_FILLING_SEVERAL_BUFFERS
    );
}

#[test]
fn system_folders_are_the_same_as_when_read_alone() {
    for folder in ["/", "/usr/bin", "/System/Library", "/System/Volumes"] {
        assert!(!list_and_compare(Path::new(folder)).is_empty(), "{folder}");
    }
}

#[test]
fn files_and_links_need_no_direct_read() {
    let sandbox = TempDir::new().unwrap();
    fs::write(sandbox.path().join("file"), "content").unwrap();
    symlink("file", sandbox.path().join("link")).unwrap();
    let folder = open_folder(sandbox.path()).unwrap();
    assert!(has_trusted_bulk_listing(fstatfs(&folder)));
    let device = fstat(&folder).unwrap().st_dev;
    let mut listed = 0;
    let outcome = visit_entries(
        &mut |buffer| read_next_entries(&folder, buffer),
        &mut |entry| {
            let attributes = entry.attributes.unwrap();
            assert!(
                attributes.agree_with_a_direct_read(device),
                "{device} {attributes:?}"
            );
            assert!(describe_attributes(&attributes).is_some());
            listed += 1;
        },
    );
    assert_eq!(outcome.unwrap(), BulkOutcome::Complete);
    assert_eq!(listed, 2);
}

#[test]
fn a_folder_without_read_permission_is_an_error() {
    if geteuid().is_root() {
        return report_not_run("permissions do not apply to the administrator");
    }
    let sandbox = TempDir::new().unwrap();
    let locked = sandbox.path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, Permissions::from_mode(0o000)).unwrap();
    let error = super::read_dir_meta(&locked, &mut |_| panic!("nothing should be listed"));
    fs::set_permissions(&locked, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(error.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
}

#[test]
fn a_filesystem_that_cannot_be_described_is_not_trusted() {
    assert!(!has_trusted_bulk_listing(Err(Errno::IO)));
}

#[test]
fn only_a_single_layer_with_true_owners_and_its_own_bulk_listing_is_trusted() {
    let local = libc::MNT_LOCAL.cast_unsigned();
    for name in [b"apfs".as_slice(), b"hfs"] {
        assert!(is_trusted_filesystem(name, local));
        for flag in [libc::MNT_IGNORE_OWNERSHIP, libc::MNT_UNION] {
            let flags = local | flag.cast_unsigned();
            assert!(!is_trusted_filesystem(name, flags), "{flag:x}");
        }
    }
    for name in [
        b"smbfs".as_slice(),
        b"nfs",
        b"msdos",
        b"exfat",
        b"macfuse",
        b"",
    ] {
        assert!(!is_trusted_filesystem(name, local));
    }
}
