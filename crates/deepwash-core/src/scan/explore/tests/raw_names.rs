use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::slice::from_ref;

use tempfile::TempDir;

use super::fixtures::explore;
use crate::scan::tests::fixtures::write_file;

#[test]
fn a_name_that_is_not_unicode_is_kept_and_entered() {
    let sandbox = TempDir::new().unwrap();
    let folder = sandbox.path().join(OsStr::from_bytes(b"caf\xe9"));
    write_file(&folder.join("file"), 10);

    let (tree, explored) = explore(sandbox.path());

    let subfolders = tree.list_subfolders(tree.root());
    let paths: Vec<_> = subfolders.iter().map(|id| tree.find_path(*id)).collect();
    assert_eq!(paths.as_slice(), from_ref(&folder));
    assert_eq!(tree.read(subfolders[0]).files, 1);
    assert_eq!(explored.largest[0].path, folder.join("file"));
}
