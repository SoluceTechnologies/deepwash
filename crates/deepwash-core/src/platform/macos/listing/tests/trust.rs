use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{PermissionsExt, symlink};

use rustix::fs::{fstat, fstatfs};
use rustix::io::Errno;
use rustix::process::geteuid;
use tempfile::TempDir;

use crate::platform::bulk_listing::{BulkOutcome, visit_entries};
use crate::platform::macos::listing::{
    describe_attributes, has_trusted_bulk_listing, is_trusted_filesystem, open_folder,
    read_dir_meta, read_next_entries,
};
use crate::safety::tests::fixtures::report_not_run;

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
    let error = read_dir_meta(&locked, &mut |_| panic!("nothing should be listed"));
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
