use std::fs;
use std::os::unix::fs::symlink;

use tempfile::TempDir;

use super::locate_dirs;

#[test]
fn own_folders_follow_the_system_layout() {
    let home = TempDir::new().unwrap();
    let real_home = fs::canonicalize(home.path()).unwrap();
    let dirs = locate_dirs(&|name| (name == "HOME").then(|| home.path().into())).unwrap();
    assert_eq!(dirs.config, real_home.join(".config/deepwash"));
    assert_eq!(dirs.state, real_home.join("Library/Logs/deepwash"));
    assert_eq!(dirs.cache, real_home.join("Library/Caches/deepwash"));
}

#[test]
fn defaults_follow_the_real_location_of_a_linked_home() {
    let sandbox = TempDir::new().unwrap();
    let home = sandbox.path().join("home");
    let link = sandbox.path().join("link-to-home");
    fs::create_dir(&home).unwrap();
    symlink(&home, &link).unwrap();
    let real_home = fs::canonicalize(&home).unwrap();
    let dirs = locate_dirs(&|name| (name == "HOME").then(|| link.clone().into())).unwrap();
    assert_eq!(dirs.home, real_home);
    assert_eq!(dirs.config, real_home.join(".config/deepwash"));
    assert_eq!(dirs.state, real_home.join("Library/Logs/deepwash"));
    assert_eq!(dirs.cache, real_home.join("Library/Caches/deepwash"));
}
