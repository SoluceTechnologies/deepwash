use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{Dirs, PlatformError, locate_dirs};

const HOME_VARIABLE: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };

fn resolve(variables: &[(&str, PathBuf)]) -> Result<Dirs, PlatformError> {
    locate_dirs(&|wanted| {
        variables
            .iter()
            .find(|(name, _)| *name == wanted)
            .map(|(_, folder)| OsString::from(folder))
    })
}

fn sandbox_variables(sandbox: &Path) -> Vec<(&'static str, PathBuf)> {
    let home = sandbox.join("home");
    fs::create_dir(&home).unwrap();
    vec![
        (HOME_VARIABLE, home),
        ("XDG_CONFIG_HOME", sandbox.join("config")),
        ("XDG_STATE_HOME", sandbox.join("state")),
        ("XDG_CACHE_HOME", sandbox.join("cache")),
        ("APPDATA", sandbox.join("roaming")),
        ("LOCALAPPDATA", sandbox.join("local")),
    ]
}

fn replace_home(variables: &mut [(&str, PathBuf)], home: PathBuf) {
    for (name, folder) in variables {
        if *name == HOME_VARIABLE {
            folder.clone_from(&home);
        }
    }
}

#[test]
fn dirs_follow_environment() {
    let sandbox = TempDir::new().unwrap();
    let variables = sandbox_variables(sandbox.path());
    let dirs = resolve(&variables).unwrap();
    assert_eq!(
        fs::canonicalize(&dirs.home).unwrap(),
        fs::canonicalize(sandbox.path().join("home")).unwrap()
    );
    for folder in [&dirs.config, &dirs.state, &dirs.cache] {
        assert!(folder.starts_with(sandbox.path()), "{}", folder.display());
    }
}

#[test]
fn missing_home_names_the_variable() {
    let sandbox = TempDir::new().unwrap();
    let mut variables = sandbox_variables(sandbox.path());
    variables.retain(|(name, _)| *name != HOME_VARIABLE);
    let error = resolve(&variables).unwrap_err();
    assert!(error.to_string().starts_with(HOME_VARIABLE));
    assert!(matches!(
        error,
        PlatformError::VariableNotSet { variable } if variable == HOME_VARIABLE
    ));
}

#[test]
fn relative_or_empty_home_names_the_variable() {
    let sandbox = TempDir::new().unwrap();
    let mut variables = sandbox_variables(sandbox.path());
    for home in ["some/home", ""] {
        replace_home(&mut variables, PathBuf::from(home));
        let error = resolve(&variables).unwrap_err();
        assert!(matches!(
            error,
            PlatformError::VariableNotAbsolute { variable, .. } if variable == HOME_VARIABLE
        ));
    }
}

#[test]
fn home_that_does_not_exist_is_refused() {
    let sandbox = TempDir::new().unwrap();
    let mut variables = sandbox_variables(sandbox.path());
    replace_home(&mut variables, sandbox.path().join("missing"));
    let error = resolve(&variables).unwrap_err();
    assert!(matches!(error, PlatformError::HomeNotReachable { .. }));
}

#[cfg(unix)]
#[test]
fn linked_home_is_resolved() {
    let sandbox = TempDir::new().unwrap();
    let mut variables = sandbox_variables(sandbox.path());
    let link = sandbox.path().join("link-to-home");
    std::os::unix::fs::symlink(sandbox.path().join("home"), &link).unwrap();
    replace_home(&mut variables, link);
    assert_eq!(
        resolve(&variables).unwrap().home,
        fs::canonicalize(sandbox.path().join("home")).unwrap()
    );
}
