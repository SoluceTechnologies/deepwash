use std::path::Path;

use super::{normalize_for_comparison, simplify_verbatim_prefix};
use crate::platform::mounts::{Mount, Mounts};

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
    let mounts = Mounts::from_entries(
        [r"C:\", r"C:\Work\Data\"]
            .map(Mount::on_a_local_disk)
            .into(),
    )
    .unwrap();
    for path in [r"C:\Work", r"c:\work\data", r"\\?\C:\WORK"] {
        assert_eq!(
            mounts.at_or_below(Path::new(path)),
            Some(Path::new(r"C:\Work\Data"))
        );
    }
    assert_eq!(mounts.at_or_below(Path::new(r"C:\Work\Database")), None);
    assert_eq!(mounts.at_or_below(Path::new(r"D:\Work")), None);
}
