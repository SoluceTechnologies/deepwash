use std::path::Path;

use tempfile::TempDir;

use super::locate_dirs;
use crate::platform::PlatformError;

#[test]
fn own_folders_follow_the_system_layout() {
    let home = TempDir::new().unwrap();
    let dirs = locate_dirs(&|name| match name {
        "USERPROFILE" => Some(home.path().into()),
        "APPDATA" => Some(r"C:\Data\Roaming".into()),
        "LOCALAPPDATA" => Some(r"C:\Data\Local".into()),
        _ => None,
    })
    .unwrap();
    assert_eq!(dirs.config, Path::new(r"C:\Data\Roaming\deepwash"));
    assert_eq!(dirs.state, Path::new(r"C:\Data\Local\deepwash\log"));
    assert_eq!(dirs.cache, Path::new(r"C:\Data\Local\deepwash\cache"));
    assert!(!dirs.home.to_string_lossy().starts_with(r"\\?\"));
}

#[test]
fn missing_data_folder_names_the_variable() {
    let home = TempDir::new().unwrap();
    let error = locate_dirs(&|name| (name != "APPDATA").then(|| home.path().into())).unwrap_err();
    assert!(matches!(
        error,
        PlatformError::VariableNotSet {
            variable: "APPDATA"
        }
    ));
}
