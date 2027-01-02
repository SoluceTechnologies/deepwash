use std::fs;
use std::os::unix::fs::symlink;

use super::workshop::{SharedCaches, expect_left, set_mode};
use crate::exec::owner::{NotOffered, OwnerFolders};
use crate::model::{CancelToken, OwnerCommand};
use crate::safety::System;

fn refuse_the_place(caches: &SharedCaches, expected: &str) {
    let tools = caches.tools();
    let reason = tools.open_place(&caches.place).unwrap_err();
    assert!(reason.contains(expected), "{reason}");
    let folders = OwnerFolders {
        home: &caches.system.home,
        local_data: &caches.system.home,
        only_entry: None,
    };
    let offers = tools.search(
        OwnerCommand::SystemCaches,
        System::MacOs,
        &folders,
        &CancelToken::new(),
    );
    let offers = offers.unwrap();
    assert!(offers.found.is_empty());
    assert_eq!(offers.missing, [reason]);
}

#[test]
fn a_shared_folder_with_the_sticky_bit_is_accepted() {
    let caches = SharedCaches::new();
    for mode in [0o1777, 0o1775, 0o755] {
        set_mode(&caches.place, mode);
        caches.tools().open_place(&caches.place).unwrap();
    }
}

#[test]
fn a_folder_in_which_others_can_replace_an_entry_is_refused() {
    for mode in [0o777, 0o775, 0o757] {
        let caches = SharedCaches::new();
        caches.plant("good");
        let fingerprint = caches.read_fingerprint("good");
        set_mode(&caches.place, mode);
        refuse_the_place(&caches, "another account than the one of the administrator");
        expect_left(caches.remove(&fingerprint), "can replace");
        assert!(caches.place.join("good/deep/two").exists());
    }
}

#[test]
fn a_folder_that_others_can_replace_as_a_whole_is_refused() {
    for mode in [0o775, 0o757, 0o1777] {
        let caches = SharedCaches::new();
        set_mode(caches.place.parent().unwrap(), mode);
        refuse_the_place(&caches, "can replace");
    }
}

#[test]
fn a_folder_of_another_account_is_refused() {
    let caches = SharedCaches::new();
    let mut tools = caches.tools();
    tools.system_programs.administrator += 1;
    assert!(tools.open_place(&caches.place).is_err());
}

#[test]
fn a_folder_behind_a_link_is_refused() {
    for depth in [0, 1] {
        let caches = SharedCaches::new();
        caches.plant("good");
        let moved = caches.place.ancestors().nth(depth).unwrap();
        let away = caches.system.in_root("away");
        fs::rename(moved, &away).unwrap();
        symlink(&away, moved).unwrap();
        refuse_the_place(&caches, "is behind a link");
    }
}

#[test]
fn nothing_is_said_where_the_folder_does_not_exist() {
    let caches = SharedCaches::new();
    fs::remove_dir(&caches.place).unwrap();
    let folders = OwnerFolders {
        home: &caches.system.home,
        local_data: &caches.system.home,
        only_entry: None,
    };
    let offers = caches.tools().search(
        OwnerCommand::SystemCaches,
        System::MacOs,
        &folders,
        &CancelToken::new(),
    );
    assert_eq!(offers.err(), Some(NotOffered::NothingToDo));
}
