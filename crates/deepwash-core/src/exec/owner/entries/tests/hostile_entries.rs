use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;
use std::path::Path;

use super::workshop::{SharedCaches, make_link_old, make_old, set_days, set_mode};
use crate::platform::questions::WatchedPlace;
use crate::safety::tests::fixtures::create_mount_table_with_servers;

fn expect_it_alone_is_left(change: impl FnOnce(&Path)) {
    let caches = SharedCaches::new();
    caches.plant("good");
    let changed = caches.plant("changed");
    assert_eq!(caches.list_found(), ["changed", "good"]);
    change(&changed);
    assert_eq!(caches.list_found(), ["good"]);
    let entries = caches.tools().find_entries(&caches.place, None).unwrap();
    assert_eq!(entries.left_alone, 1);
}

#[test]
fn an_entry_of_another_account_is_left_alone() {
    let caches = SharedCaches::new();
    caches.plant("good");
    let mut tools = caches.tools();
    tools.system_programs.administrator += 1;
    assert!(caches.list_found_with(&tools).is_empty());
}

#[test]
fn an_entry_that_is_or_holds_a_mounted_disk_is_left_alone_and_never_asked() {
    let caches = SharedCaches::new();
    let tool = caches.plant("tool");
    caches.plant("other");
    for server in [tool.clone(), tool.join("deep")] {
        let mounts = create_mount_table_with_servers(std::slice::from_ref(&server));
        let watched = WatchedPlace::start(&tool);
        let entries = caches.tools();
        let entries = entries.find_entries_beside(&caches.place, None, &mounts);
        let entries = entries.unwrap();
        watched.assert_never_asked();
        let names: Vec<&str> = entries
            .found
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!((names, entries.left_alone), (vec!["other"], 1));
    }
}

#[test]
fn a_link_planted_in_the_folder_is_left_alone() {
    let caches = SharedCaches::new();
    let elsewhere = caches.system.in_root("elsewhere");
    caches.system.fill(&elsewhere, 10);
    make_old(&elsewhere);
    let link = caches.place.join("link");
    symlink(&elsewhere, &link).unwrap();
    make_link_old(&link);
    assert!(caches.list_found().is_empty());
}

#[test]
fn an_entry_in_which_others_may_write_is_left_alone() {
    for mode in [0o775, 0o757, 0o1777, 0o2775] {
        expect_it_alone_is_left(|entry| set_mode(entry, mode));
        expect_it_alone_is_left(|entry| set_mode(&entry.join("deep"), mode));
    }
    for mode in [0o664, 0o646] {
        expect_it_alone_is_left(|entry| set_mode(&entry.join("deep/two"), mode));
    }
}

#[test]
fn an_entry_that_changed_in_the_last_days_is_left_alone() {
    expect_it_alone_is_left(|entry| set_days(entry, 6));
    expect_it_alone_is_left(|entry| {
        fs::write(entry.join("deep/two"), "new").unwrap();
    });
    expect_it_alone_is_left(|entry| {
        fs::write(entry.join("deep/three"), "new").unwrap();
        make_old(&entry.join("deep/three"));
    });
}

#[test]
fn an_entry_that_cannot_be_read_whole_is_left_alone() {
    if rustix::process::geteuid().is_root() {
        return crate::safety::tests::fixtures::report_not_run("root reads every folder");
    }
    expect_it_alone_is_left(|entry| set_mode(&entry.join("deep"), 0o311));
}

#[test]
fn an_entry_that_holds_a_socket_is_left_alone() {
    expect_it_alone_is_left(|entry| {
        UnixListener::bind(entry.join("socket")).unwrap();
        for folder in [entry, &entry.join("deep")] {
            make_old(&folder.join(if folder == entry { "one" } else { "two" }));
        }
        let date = fs::metadata(entry.join("one")).unwrap().modified().unwrap();
        fs::File::open(entry).unwrap().set_modified(date).unwrap();
    });
}

#[test]
fn a_name_that_would_not_be_read_as_it_is_written_is_left_alone() {
    let caches = SharedCaches::new();
    for name in ["{1}", "line\nbreak", "back\\slash", "turned\u{202e}round"] {
        caches.plant(name);
    }
    caches.plant("with space:and 'quotes'");
    assert_eq!(caches.list_found(), ["with space:and 'quotes'"]);
}

#[test]
fn a_link_inside_an_entry_does_not_lead_the_search_outside() {
    let caches = SharedCaches::new();
    let entry = caches.plant("good");
    let new = caches.system.in_root("elsewhere");
    caches.system.fill(&new, 10);
    symlink(&new, entry.join("link")).unwrap();
    set_days(&entry, 30);
    assert!(caches.list_found().is_empty(), "the link itself is new");
}

#[test]
fn an_entry_with_a_file_that_has_another_name_elsewhere_is_left_alone() {
    let caches = SharedCaches::new();
    let entry = caches.plant("tool");
    assert_eq!(caches.list_found(), ["tool"]);
    std::fs::hard_link(entry.join("one"), caches.system.in_root("other-name")).unwrap();
    assert!(caches.list_found().is_empty());
}
