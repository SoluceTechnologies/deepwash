use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use tempfile::TempDir;

use super::locate_dirs;

#[test]
fn defaults_are_used_without_variables() {
    let home = TempDir::new().unwrap();
    let real_home = fs::canonicalize(home.path()).unwrap();
    let dirs = locate_dirs(&|name| (name == "HOME").then(|| home.path().into())).unwrap();
    assert_eq!(dirs.config, real_home.join(".config/deepwash"));
    assert_eq!(dirs.state, real_home.join(".local/state/deepwash"));
    assert_eq!(dirs.cache, real_home.join(".cache/deepwash"));
}

#[test]
fn absolute_variables_replace_the_defaults() {
    let home = TempDir::new().unwrap();
    let dirs = locate_dirs(&|name| match name {
        "HOME" => Some(home.path().into()),
        "XDG_CONFIG_HOME" => Some(OsString::from("/custom/config")),
        "XDG_STATE_HOME" => Some(OsString::from("/custom/state")),
        "XDG_CACHE_HOME" => Some(OsString::from("/custom/cache")),
        _ => None,
    })
    .unwrap();
    assert_eq!(dirs.config, Path::new("/custom/config/deepwash"));
    assert_eq!(dirs.state, Path::new("/custom/state/deepwash"));
    assert_eq!(dirs.cache, Path::new("/custom/cache/deepwash"));
}

#[test]
fn relative_or_empty_variables_are_ignored() {
    let home = TempDir::new().unwrap();
    let real_home = fs::canonicalize(home.path()).unwrap();
    for ignored in ["relative/folder", ""] {
        let dirs = locate_dirs(&|name| {
            if name == "HOME" {
                Some(home.path().into())
            } else {
                Some(OsString::from(ignored))
            }
        })
        .unwrap();
        assert_eq!(dirs.config, real_home.join(".config/deepwash"));
        assert_eq!(dirs.state, real_home.join(".local/state/deepwash"));
        assert_eq!(dirs.cache, real_home.join(".cache/deepwash"));
    }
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
    assert_eq!(dirs.state, real_home.join(".local/state/deepwash"));
    assert_eq!(dirs.cache, real_home.join(".cache/deepwash"));
}
