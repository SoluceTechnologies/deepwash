use tempfile::TempDir;

use super::free_space;

#[test]
fn free_space_is_known_for_an_existing_folder_only() {
    let sandbox = TempDir::new().unwrap();
    assert!(free_space(sandbox.path()).unwrap() > 0);
    assert!(free_space(&sandbox.path().join("missing")).is_err());
}
