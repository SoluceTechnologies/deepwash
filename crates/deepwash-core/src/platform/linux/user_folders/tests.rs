use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{find_folder, locate_download_folders};
use crate::test_dirs::make_dirs;

fn find(text: &str) -> Option<PathBuf> {
    find_folder(text, "XDG_DOWNLOAD_DIR", Path::new("/home/zoe"))
}

#[test]
fn a_folder_is_read_as_its_documentation_writes_it() {
    for (text, expected) in [
        (
            r#"XDG_DOWNLOAD_DIR="$HOME/Téléchargements""#,
            "/home/zoe/Téléchargements",
        ),
        (r#"XDG_DOWNLOAD_DIR="/data/new files/""#, "/data/new files"),
        (
            r#"XDG_DOWNLOAD_DIR="$HOME/a \"b\" \$c""#,
            r#"/home/zoe/a "b" $c"#,
        ),
        (r#"XDG_DOWNLOAD_DIR="$HOME/""#, "/home/zoe"),
        (r#"XDG_DOWNLOAD_DIR="$HOME""#, "/home/zoe"),
        (
            "XDG_DOWNLOAD_DIR=\"$HOME/old\"\nXDG_DOWNLOAD_DIR=\"$HOME/new\"",
            "/home/zoe/new",
        ),
    ] {
        assert_eq!(find(text), Some(expected.into()), "{text}");
    }
    for text in [
        "",
        r#"# XDG_DOWNLOAD_DIR="$HOME/a""#,
        r#"XDG_DOWNLOAD_DIR="relative""#,
        "XDG_DOWNLOAD_DIR=$HOME/a",
        r#"XDG_DESKTOP_DIR="$HOME/a""#,
    ] {
        assert_eq!(find(text), None, "{text}");
    }
}

#[test]
fn the_usual_folders_are_used_when_nothing_else_is_written() {
    let sandbox = TempDir::new().unwrap();
    let dirs = make_dirs(sandbox.path());
    let usual = ["Downloads", "Desktop"].map(|name| dirs.home.join(name));
    assert_eq!(locate_download_folders(&dirs), usual);
    fs::create_dir_all(dirs.home.join(".config")).unwrap();
    let settings = dirs.home.join(".config/user-dirs.dirs");
    fs::write(&settings, "XDG_DESKTOP_DIR=\"$HOME/Bureau\"\n").unwrap();
    let folders = locate_download_folders(&dirs);
    assert_eq!(folders, [usual[0].clone(), dirs.home.join("Bureau")]);
    let moved = dirs.config.with_file_name("user-dirs.dirs");
    fs::write(moved, "XDG_DOWNLOAD_DIR=\"/data\"\n").unwrap();
    let folders = locate_download_folders(&dirs);
    assert_eq!(folders, [PathBuf::from("/data"), usual[1].clone()]);
}
