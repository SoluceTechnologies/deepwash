use std::path::Path;

use super::Home;

#[test]
fn a_place_in_the_home_folder_is_short_and_can_be_written_in_full_again() {
    let home = Home::new(Path::new("/home/zoe"));
    for (whole, short) in [
        ("/home/zoe", "~"),
        ("/home/zoe/", "~/"),
        ("/home/zoe/Projects/app", "~/Projects/app"),
    ] {
        assert_eq!(home.shorten(whole), short);
        assert_eq!(home.write_in_full(short), whole);
    }
}

#[test]
fn another_place_stays_as_it_is() {
    let home = Home::new(Path::new("/home/zoe"));
    for place in [
        "/home/zoe-old",
        "/srv/home/zoe",
        "home/zoe",
        "~other",
        "a~",
        "",
    ] {
        assert_eq!(home.shorten(place), place);
        assert_eq!(home.write_in_full(place), place);
    }
}

#[test]
fn a_home_that_is_not_known_or_is_the_root_changes_nothing() {
    assert_eq!(Home::default().shorten("/srv/app"), "/srv/app");
    assert_eq!(Home::default().write_in_full("~/app"), "~/app");
    let root = Home::new(Path::new("/"));
    assert_eq!(root.shorten("/srv/app"), "/srv/app");
    assert_eq!(root.write_in_full("~/app"), "~/app");
}
