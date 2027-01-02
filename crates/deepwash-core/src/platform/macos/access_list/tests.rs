use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use super::{gives_rights_beyond_its_mode, is_held_by_the_system};

fn change(program: &str, words: &[&str], path: &Path) {
    let status = Command::new(program).args(words).arg(path).status();
    assert!(status.unwrap().success(), "{program} {words:?}");
}

#[test]
fn an_access_list_that_allows_something_is_seen_and_one_that_only_refuses_is_not() {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("file");
    fs::write(&file, "content").unwrap();
    for path in [folder.path(), &file] {
        assert!(!gives_rights_beyond_its_mode(path).unwrap());
        change("/bin/chmod", &["+a", "everyone deny delete"], path);
        assert!(!gives_rights_beyond_its_mode(path).unwrap());
        change("/bin/chmod", &["+a", "everyone allow write"], path);
        assert!(gives_rights_beyond_its_mode(path).unwrap());
        change("/bin/chmod", &["-N"], path);
        assert!(!gives_rights_beyond_its_mode(path).unwrap());
    }
}

#[test]
fn a_file_that_even_root_cannot_remove_is_seen() {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("file");
    fs::write(&file, "content").unwrap();
    assert!(!is_held_by_the_system(
        &fs::symlink_metadata(&file).unwrap()
    ));
    change("/usr/bin/chflags", &["uchg"], &file);
    assert!(is_held_by_the_system(&fs::symlink_metadata(&file).unwrap()));
    change("/usr/bin/chflags", &["nouchg"], &file);
}
