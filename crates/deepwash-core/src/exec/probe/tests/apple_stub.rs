use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::exec::probe::apple_stub::replace_stub;

const STUB: &str = "/usr/bin/git";

fn create_developer_folder(sandbox: &TempDir) -> PathBuf {
    let folder = sandbox.path().join("developer");
    let git = folder.join("usr/bin/git");
    fs::create_dir_all(git.parent().unwrap()).unwrap();
    fs::write(&git, "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    }
    folder
}

#[test]
fn without_developer_tools_the_apple_stub_is_not_git() {
    let sandbox = TempDir::new().unwrap();
    let missing = sandbox.path().join("missing");
    assert_eq!(replace_stub(STUB.into(), &[]), None);
    assert_eq!(replace_stub(STUB.into(), &[missing]), None);
}

#[test]
fn the_git_of_the_developer_tools_stands_in_for_the_stub() {
    let sandbox = TempDir::new().unwrap();
    let missing = sandbox.path().join("missing");
    let developer_folder = create_developer_folder(&sandbox);
    assert_eq!(
        replace_stub(STUB.into(), &[missing, developer_folder.clone()]),
        Some(developer_folder.join("usr/bin/git"))
    );
}

#[test]
fn another_git_is_kept() {
    let other = Path::new("/opt/tools/bin/git");
    assert_eq!(replace_stub(other.into(), &[]), Some(other.into()));
}

#[cfg(target_os = "linux")]
#[test]
fn a_link_to_the_stub_is_the_stub() {
    let sandbox = TempDir::new().unwrap();
    let link = sandbox.path().join("git");
    std::os::unix::fs::symlink(STUB, &link).unwrap();
    assert_eq!(replace_stub(link, &[]), None);
}
