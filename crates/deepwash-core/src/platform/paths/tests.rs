use std::borrow::Cow;
use std::path::{MAIN_SEPARATOR_STR, Path};

use super::remove_trailing_separator;

fn clean(path: &str) -> String {
    let path = path.replace('/', MAIN_SEPARATOR_STR);
    remove_trailing_separator(Path::new(&path))
        .to_str()
        .unwrap()
        .replace(MAIN_SEPARATOR_STR, "/")
}

#[test]
fn trailing_separators_and_dots_are_removed() {
    for path in [
        "/work/link/",
        "/work/link//",
        "/work/link/.",
        "/work/link/./",
    ] {
        assert_eq!(clean(path), "/work/link", "{path}");
    }
}

#[test]
fn root_and_current_folder_are_kept() {
    assert_eq!(clean("/"), "/");
    assert_eq!(clean("."), ".");
    assert_eq!(clean(""), "");
}

#[test]
fn parent_folder_is_never_simplified() {
    assert_eq!(clean("/work/link/.."), "/work/link/..");
    assert_eq!(clean("/work/link/../"), "/work/link/..");
    assert_eq!(clean("/work/../link"), "/work/../link");
}

#[test]
fn a_path_with_nothing_to_remove_is_not_rebuilt() {
    for path in [
        ".",
        "",
        "/work/link",
        "/work/./link",
        "/work/link/..",
        "/work/a.",
    ] {
        let path = path.replace('/', MAIN_SEPARATOR_STR);
        let cleaned = remove_trailing_separator(Path::new(&path));
        assert!(matches!(cleaned, Cow::Borrowed(_)), "{path}");
    }
}
