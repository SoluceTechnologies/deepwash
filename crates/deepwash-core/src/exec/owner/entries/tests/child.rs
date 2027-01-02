use std::fs;
use std::os::unix::fs::symlink;

use super::workshop::{SharedCaches, expect_left, make_link_old, make_old, set_mode};
use crate::exec::owner::entries::EntryAnswer;
use crate::exec::owner::entries::names::write_fingerprint;
use crate::platform::metadata;

const CHANGED: &str = "no longer what the scan found";

#[test]
fn the_entry_with_the_fingerprint_goes_and_no_other() {
    let caches = SharedCaches::new();
    for name in ["first", "second", "third"] {
        caches.plant(name);
    }
    let fingerprint = caches.read_fingerprint("second");
    assert_eq!(caches.remove(&fingerprint), EntryAnswer::Removed);
    assert_eq!(caches.list_found(), ["first", "third"]);
    assert!(!caches.place.join("second").exists());
    expect_left(caches.remove(&fingerprint), CHANGED);
}

#[test]
fn an_entry_replaced_after_the_scan_stays() {
    let caches = SharedCaches::new();
    let entry = caches.plant("tool");
    let fingerprint = caches.read_fingerprint("tool");
    fs::rename(&entry, caches.system.in_root("old")).unwrap();
    caches.plant("tool");
    expect_left(caches.remove(&fingerprint), CHANGED);
    assert!(entry.join("deep/two").exists());
}

#[test]
fn an_entry_that_took_another_name_stays() {
    let caches = SharedCaches::new();
    let entry = caches.plant("tool");
    let fingerprint = caches.read_fingerprint("tool");
    let renamed = caches.place.join("renamed");
    fs::rename(&entry, &renamed).unwrap();
    assert_eq!(caches.list_found(), ["renamed"]);
    expect_left(caches.remove(&fingerprint), CHANGED);
    assert!(renamed.join("deep/two").exists());
}

#[test]
fn the_fingerprint_of_another_folder_removes_nothing() {
    let caches = SharedCaches::new();
    caches.plant("tool");
    let other = caches.system.in_root("Library/Logs/tool");
    caches.system.fill(&other, 10);
    make_old(&other);
    let identity = metadata(&other).unwrap().identity;
    let fingerprint = write_fingerprint("tool", &identity).unwrap();
    for given in [fingerprint.as_str(), "", "0-0-0-0", "/Library/Caches/tool"] {
        expect_left(caches.remove(given), CHANGED);
    }
    assert!(other.exists() && caches.place.join("tool/deep/two").exists());
}

#[test]
fn an_entry_that_others_can_change_since_the_scan_stays() {
    let caches = SharedCaches::new();
    let entry = caches.plant("tool");
    let fingerprint = caches.read_fingerprint("tool");
    set_mode(&entry.join("deep"), 0o777);
    expect_left(caches.remove(&fingerprint), CHANGED);
    assert!(entry.join("deep/two").exists());
}

#[test]
fn a_link_inside_an_entry_goes_and_what_it_leads_to_stays() {
    let caches = SharedCaches::new();
    let entry = caches.plant("tool");
    let elsewhere = caches.system.in_root("elsewhere");
    caches.system.fill(&elsewhere, 10);
    symlink(&elsewhere, entry.join("link")).unwrap();
    make_link_old(&entry.join("link"));
    make_old(&entry);
    let fingerprint = caches.read_fingerprint("tool");
    assert_eq!(caches.remove(&fingerprint), EntryAnswer::Removed);
    assert!(!entry.exists() && elsewhere.join("package").exists());
}

#[test]
fn an_entry_that_holds_a_protected_name_stays() {
    let caches = SharedCaches::new();
    let entry = caches.plant("tool");
    caches.system.fill(&entry.join("deep/.ssh"), 10);
    set_mode(&entry.join("deep/.ssh/package"), 0o600);
    make_old(&entry);
    let fingerprint = caches.read_fingerprint("tool");
    expect_left(caches.remove(&fingerprint), "which Deepwash never removes");
    assert!(entry.join("one").exists() && entry.join("deep/.ssh/package").exists());
}

#[test]
fn an_entry_that_is_or_holds_a_mounted_disk_stays() {
    let caches = SharedCaches::new();
    let entry = caches.plant("tool");
    let fingerprint = caches.read_fingerprint("tool");
    for mounted in [entry.clone(), entry.join("deep")] {
        let answer = caches.remove_beside_mounts(&fingerprint, vec![mounted]);
        expect_left(answer, "another filesystem is mounted");
    }
    assert!(entry.join("deep/two").exists());
}

#[test]
fn a_single_file_goes_too() {
    let caches = SharedCaches::new();
    let file = caches.place.join("store.index");
    fs::write(&file, "index").unwrap();
    set_mode(&file, 0o600);
    make_old(&file);
    let fingerprint = caches.read_fingerprint("store.index");
    assert_eq!(caches.remove(&fingerprint), EntryAnswer::Removed);
    assert!(!file.exists());
}
