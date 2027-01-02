use super::fixtures::{TestHome, list_one, make_snap};
use crate::safety::System;

const FONTS: &str = "computer/var/snap/draw/common/fontconfig";
const BY_PATH: &str = "04aabc0a78ac019cf9454389977116d2-le64.cache-9";
const BY_NUMBER: &str = "0c9eb80e-bd1c-3654-1ebe-2852d3bb0c49-le64.cache-7";

fn is_offered(home: &TestHome) -> bool {
    let draw = make_snap("draw");
    let leftovers = home.find(System::Linux, &draw, &list_one(&draw));
    !leftovers.found.is_empty()
}

fn create_fonts(more: &str) -> TestHome {
    let home = TestHome::with(&[&format!("{FONTS}/{BY_PATH}")]);
    home.home.create_file(&format!("{FONTS}/{more}"));
    home
}

#[test]
fn a_font_cache_that_the_snap_made_says_nothing() {
    for name in [
        "CACHEDIR.TAG",
        "fonts.conf",
        BY_NUMBER,
        "04aabc0a78ac019cf9454389977116d2-be32d4.cache-12",
    ] {
        assert!(is_offered(&create_fonts(name)), "{name}");
    }
}

#[test]
fn anything_else_among_the_fonts_makes_the_snap_stay() {
    for name in [
        "notes.txt",
        "FONTS.CONF",
        "04aabc0a78ac019cf9454389977116d2",
        "04aabc0a78ac019cf9454389977116d2-le64.cache-",
        "04aabc0a78ac019cf9454389977116d2-le64.cache-9.txt",
        "04aabc0a78ac019cf9454389977116d2-key.cache-9",
        "04AABC0A78AC019CF9454389977116D2-le64.cache-9",
        "04aabc0a78ac019cf9454389977116d-le64.cache-9",
        "04aabc0a78ac019cf945438997711-6d2-le64.cache-9",
        "0c9eb80e-bd1c-3654-1ebe2852-d3bb0c49-le64.cache-7",
        "inside/CACHEDIR.TAG",
    ] {
        assert!(!is_offered(&create_fonts(name)), "{name}");
    }
}

#[test]
fn a_font_cache_in_another_place_makes_the_snap_stay() {
    for place in [
        "computer/var/snap/draw/common",
        "computer/var/snap/draw/common/mine/fontconfig",
        "computer/var/snap/draw/current/fontconfig",
        "computer/var/snap/draw/97/fontconfig",
    ] {
        let home = TestHome::with(&[&format!("{place}/{BY_PATH}")]);
        assert!(!is_offered(&home), "{place}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_among_the_fonts_or_to_them_makes_the_snap_stay() {
    use crate::safety::tests::fixtures::link_to_folder;

    let home = create_fonts("fonts.conf");
    let other_version = "04aabc0a78ac019cf9454389977116d2-le64.cache-10";
    let link = home.home.path(FONTS).join(other_version);
    link_to_folder(std::path::Path::new(BY_PATH), &link);
    assert!(!is_offered(&home));

    let home = TestHome::with(&[&format!("computer/elsewhere/{BY_PATH}")]);
    home.home.create_folder("computer/var/snap/draw/common");
    link_to_folder(
        &home.home.path("computer/elsewhere"),
        &home.home.path(FONTS),
    );
    assert!(!is_offered(&home));

    let home = TestHome::with(&[&format!("computer/elsewhere/fontconfig/{BY_PATH}")]);
    home.home.create_folder("computer/var/snap/draw");
    link_to_folder(
        &home.home.path("computer/elsewhere"),
        &home.home.path("computer/var/snap/draw/common"),
    );
    assert!(!is_offered(&home));
}
