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
        "0BD3DC0958FA2205AAAA8EBB13E2872B-le64.cache-9",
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
mod links {
    use std::path::Path;

    use super::{BY_PATH, FONTS, TestHome, create_fonts, is_offered};
    use crate::safety::tests::fixtures::link_to_folder;

    const OTHER_VERSION: &str = "04aabc0a78ac019cf9454389977116d2-le64.cache-10";

    fn link(name: &str, target: &str) -> TestHome {
        let home = create_fonts("fonts.conf");
        link_to_folder(Path::new(target), &home.home.path(FONTS).join(name));
        home
    }

    #[test]
    fn a_link_to_another_version_of_the_same_cache_says_nothing() {
        assert!(is_offered(&link(OTHER_VERSION, BY_PATH)));
    }

    #[test]
    fn any_other_link_among_the_fonts_makes_the_snap_stay() {
        let other_fonts = "0bd3dc0958fa2205aaaa8ebb13e2872b-le64.cache-10";
        let other_processor = "04aabc0a78ac019cf9454389977116d2-be64.cache-10";
        let inside = format!("../fontconfig/{BY_PATH}");
        for (name, target) in [
            (other_fonts, BY_PATH),
            (other_processor, BY_PATH),
            ("notes", BY_PATH),
            ("CACHEDIR.TAG", "fonts.conf"),
            (OTHER_VERSION, "fonts.conf"),
            (
                OTHER_VERSION,
                "04aabc0a78ac019cf9454389977116d2-le64.cache-11",
            ),
            (OTHER_VERSION, OTHER_VERSION),
            (OTHER_VERSION, &inside),
            (OTHER_VERSION, "/etc/passwd"),
        ] {
            assert!(!is_offered(&link(name, target)), "{name} -> {target}");
        }
        let home = link(
            OTHER_VERSION,
            "04aabc0a78ac019cf9454389977116d2-le64.cache-11",
        );
        let folder = format!("{FONTS}/04aabc0a78ac019cf9454389977116d2-le64.cache-11");
        home.home.create_folder(&folder);
        assert!(!is_offered(&home), "a link to a folder");
    }

    #[test]
    fn a_link_to_the_fonts_makes_the_snap_stay() {
        let home = TestHome::with(&[&format!("computer/elsewhere/{BY_PATH}")]);
        home.home.create_folder("computer/var/snap/draw/common");
        let elsewhere = home.home.path("computer/elsewhere");
        link_to_folder(&elsewhere, &home.home.path(FONTS));
        assert!(!is_offered(&home));

        let home = TestHome::with(&[&format!("computer/elsewhere/fontconfig/{BY_PATH}")]);
        home.home.create_folder("computer/var/snap/draw");
        let common = home.home.path("computer/var/snap/draw/common");
        link_to_folder(&home.home.path("computer/elsewhere"), &common);
        assert!(!is_offered(&home));
    }
}
