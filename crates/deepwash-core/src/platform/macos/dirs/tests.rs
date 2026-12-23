use tempfile::TempDir;

use super::locate_dirs;

#[test]
fn own_folders_follow_the_system_layout() {
    let home = TempDir::new().unwrap();
    let dirs = locate_dirs(&|name| (name == "HOME").then(|| home.path().into())).unwrap();
    assert_eq!(dirs.config, home.path().join(".config/deepwash"));
    assert_eq!(dirs.state, home.path().join("Library/Logs/deepwash"));
    assert_eq!(dirs.cache, home.path().join("Library/Caches/deepwash"));
}
