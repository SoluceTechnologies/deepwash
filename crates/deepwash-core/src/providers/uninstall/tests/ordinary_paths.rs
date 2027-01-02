use super::fixtures::{TestHome, list_one, make_bundle, make_snap};
use crate::providers::uninstall::{LeftoverKind, Search};
use crate::safety::System;

#[test]
fn a_place_on_another_disk_is_left_alone_and_told() {
    let draw = make_bundle("Draw", "com.acme.draw");
    let installed = list_one(&draw);
    let place = "Library/Caches/com.acme.draw";
    for (mount, told, word_for_a_server) in [
        ("Library", "Library", "on a server"),
        ("Library/Caches", "Library/Caches", "on a server"),
        (place, place, "another disk"),
        ("Library/Caches/com.acme.draw/a/b", place, "another disk"),
    ] {
        for (is_remote, word) in [(false, "another disk"), (true, word_for_a_server)] {
            let mut home = TestHome::with(&["Library/Caches/com.acme.draw/file"]);
            home.mount(mount, is_remote);
            let leftovers = home.find(System::MacOs, &draw, &installed);
            assert_eq!(leftovers.found, [], "{mount}");
            let reasons = home.read_reasons(&leftovers);
            assert_eq!(reasons.len(), 1, "{mount}");
            assert_eq!(reasons[0].0, told);
            assert!(reasons[0].1.contains(word), "{}", reasons[0].1);
        }
    }
}

#[test]
fn a_mount_is_told_without_looking_at_it() {
    let draw = make_snap("draw");
    let mut home = TestHome::with(&["snap/other/file"]);
    home.mount("snap/draw", true);
    let leftovers = home.find(System::Linux, &draw, &list_one(&draw));
    assert_eq!(home.read_reasons(&leftovers)[0].0, "snap/draw");
}

#[test]
fn a_home_on_a_server_is_never_asked() {
    let draw = make_snap("draw");
    let installed = list_one(&draw);
    let mut home = TestHome::with(&["snap/draw/file"]);
    home.mount("", true);
    let leftovers = home.find(System::Linux, &draw, &installed);
    assert_eq!(leftovers.found, []);
    assert!(leftovers.left_alone[0].why.contains("on a server"));
    home.mount("", false);
    assert_eq!(home.list(System::Linux, &draw, &installed).len(), 1);
}

#[test]
fn a_folder_written_in_another_case_is_offered_only_when_the_disk_takes_both_for_one() {
    let home = TestHome::with(&["Library/Caches/com.Acme.Draw/file"]);
    let draw = make_bundle("Draw", "com.acme.draw");
    let found = home.list(System::MacOs, &draw, &list_one(&draw));
    let disk_ignores_case = home.home.path("library/caches").exists();
    let real = (
        "Library/Caches/com.Acme.Draw".to_string(),
        LeftoverKind::Cache,
    );
    let expected = if disk_ignores_case {
        vec![real]
    } else {
        vec![]
    };
    assert_eq!(found, expected);
}

#[test]
fn the_search_of_this_computer_reads_its_own_mounts() {
    let home = TestHome::with(&["snap/deepwash-made-up/file"]);
    let draw = make_snap("deepwash-made-up");
    let installed = list_one(&draw);
    let search = Search::new(&installed, &home.home.dirs).unwrap();
    let leftovers = search.find_left_by(&draw);
    assert_eq!(leftovers.left_alone, []);
    let count = usize::from(System::CURRENT == System::Linux);
    assert_eq!(leftovers.found.len(), count);
    let nothing = search.find_left_by(&make_snap("deepwash-gone"));
    assert_eq!(nothing, Default::default());
}
