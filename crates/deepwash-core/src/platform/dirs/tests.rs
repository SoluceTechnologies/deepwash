use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{Dirs, PlatformError, locate_dirs, resolve_path};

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
    let real_sandbox = resolve_path(sandbox.path()).unwrap();
    let variables = sandbox_variables(&real_sandbox);
    let dirs = resolve(&variables).unwrap();
    assert_eq!(dirs.home, real_sandbox.join("home"));
    for folder in [&dirs.config, &dirs.state, &dirs.cache] {
        assert!(folder.starts_with(&real_sandbox), "{}", folder.display());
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

#[cfg(unix)]
mod with_sudo {
    use std::io;

    use super::*;

    struct Accounts {
        _sandbox: TempDir,
        user: Dirs,
        administrator: PathBuf,
    }

    fn create_accounts() -> Accounts {
        let sandbox = TempDir::new().unwrap();
        let folder = resolve_path(sandbox.path()).unwrap();
        let (user, administrator) = (folder.join("user"), folder.join("administrator"));
        fs::create_dir(&user).unwrap();
        fs::create_dir(&administrator).unwrap();
        Accounts {
            _sandbox: sandbox,
            user: resolve(&[("HOME", user)]).unwrap(),
            administrator,
        }
    }

    #[test]
    fn nothing_is_written_in_the_home_of_another_account() {
        let accounts = create_accounts();
        let user = accounts.user.clone();
        let is_mine = |place: &Path| !place.starts_with(&user.home);
        let find_home = || Ok(Some(accounts.administrator.clone()));
        let dirs = accounts.user.keep_out_of_other_accounts(is_mine, find_home);
        let dirs = dirs.unwrap();
        assert!(dirs.state.starts_with(&accounts.administrator));
        assert!(dirs.cache.starts_with(&accounts.administrator));
        assert_eq!((dirs.home, dirs.config), (user.home, user.config));
    }

    #[test]
    fn a_place_of_the_administrator_is_kept_without_reading_the_account() {
        let accounts = create_accounts();
        let user = accounts.user.clone();
        let fail = || Err(io::ErrorKind::Other.into());
        let dirs = accounts.user.keep_out_of_other_accounts(|_| true, fail);
        assert_eq!(dirs.unwrap(), user);
    }

    #[test]
    fn a_folder_left_by_an_earlier_run_does_not_make_its_place_mine() {
        let accounts = create_accounts();
        let state = accounts.user.state.clone();
        fs::create_dir_all(&state).unwrap();
        let is_mine = |place: &Path| place == state;
        let find_home = || Ok(Some(accounts.administrator.clone()));
        let dirs = accounts.user.keep_out_of_other_accounts(is_mine, find_home);
        assert!(dirs.unwrap().state.starts_with(&accounts.administrator));
    }

    #[test]
    fn without_a_home_of_the_administrator_the_run_stops() {
        for (home, words) in [
            (Ok(None), "has no home folder"),
            (
                Err(io::Error::from(io::ErrorKind::TimedOut)),
                "cannot be read",
            ),
        ] {
            let home = std::cell::RefCell::new(Some(home));
            let find_home = || home.take().unwrap();
            let user = create_accounts().user;
            let refusal = user.keep_out_of_other_accounts(|_| false, find_home);
            let refusal = refusal.unwrap_err().to_string();
            assert!(refusal.contains(words), "{refusal}");
        }
    }
}
