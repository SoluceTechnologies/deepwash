use std::path::{Path, PathBuf};

use super::{normalize_for_comparison, simplify_verbatim_prefix};
use crate::platform::mounts::{Mount, Mounts};

fn mount(path: &str) -> Mount {
    Mount {
        path: PathBuf::from(path),
        is_remote: false,
    }
}

#[test]
fn verbatim_prefix_is_simplified() {
    for (verbatim, simplified) in [
        (r"\\?\C:\Users\me", r"C:\Users\me"),
        (r"\\?\C:\", r"C:\"),
        (r"\\?\UNC\server\share\folder", r"\\server\share\folder"),
        (r"C:\Users\me", r"C:\Users\me"),
        (r"\\server\share\folder", r"\\server\share\folder"),
    ] {
        assert_eq!(
            simplify_verbatim_prefix(Path::new(verbatim)),
            Path::new(simplified)
        );
    }
}

#[test]
fn comparison_ignores_letter_case_and_prefix() {
    assert_eq!(
        normalize_for_comparison(Path::new(r"\\?\C:\Users\ME")),
        normalize_for_comparison(Path::new(r"c:\users\me"))
    );
}

#[test]
fn mounted_folder_is_found_whatever_the_spelling() {
    let mounts = Mounts::from_entries(vec![mount(r"C:\"), mount(r"C:\Work\Data\")]).unwrap();
    for path in [r"C:\Work", r"c:\work\data", r"\\?\C:\WORK"] {
        assert_eq!(
            mounts.at_or_below(Path::new(path)),
            Some(Path::new(r"C:\Work\Data"))
        );
    }
    assert_eq!(mounts.at_or_below(Path::new(r"C:\Work\Database")), None);
    assert_eq!(mounts.at_or_below(Path::new(r"D:\Work")), None);
}

#[test]
fn network_share_is_remote() {
    let mounts = Mounts::from_entries(vec![mount(r"C:\")]).unwrap();
    assert!(mounts.is_remote(Path::new(r"\\server\share\folder")));
    assert!(mounts.is_remote(Path::new(r"\\?\UNC\server\share\folder")));
    assert!(!mounts.is_remote(Path::new(r"C:\Users")));
}
