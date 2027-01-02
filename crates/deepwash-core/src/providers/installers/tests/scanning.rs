use std::fs::File;
use std::time::{Duration, SystemTime};

use super::fixtures::{Downloads, LATER, explain_skip};
use super::samples::{KINDS, app_image, debian, disk_image, iso};
use crate::model::{Item, Method, Risk, Size, Target, Tool};
use crate::platform::MadeUpProgram;
use crate::platform::questions::WatchedPlace;

fn find_method(item: &Item) -> Method {
    match &item.target {
        Target::Path { method, .. } => *method,
        other => panic!("{other:?}"),
    }
}

#[test]
fn nothing_is_ticked_and_every_item_says_why() {
    let downloads = Downloads::new();
    for (position, (end, make)) in KINDS.iter().enumerate() {
        downloads.write(&format!("Downloads/{position}.{end}"), &make());
    }
    let plan = downloads.scan();
    assert_eq!(plan.items.len(), KINDS.len());
    for item in &plan.items {
        assert!(!item.preselected && item.risk != Risk::Safe, "{item:?}");
        assert_eq!(item.reasons_not_ticked.len(), 1);
        assert_eq!(item.tool, Tool::Installer);
        assert_ne!(item.size, Size::Unknown);
        assert_eq!(find_method(item), Method::Trash);
    }
}

#[test]
fn a_package_is_costly_and_a_disk_image_is_data() {
    for (name, content, risk, expected) in [
        ("a.deb", debian(), Risk::Costly, "find it again"),
        ("a.dmg", disk_image(), Risk::Data, "made yourself"),
        ("a.iso", iso(), Risk::Data, "made yourself"),
    ] {
        let downloads = Downloads::new();
        downloads.write(&format!("Downloads/{name}"), &content);
        let item = downloads.find_only();
        assert_eq!(item.risk, risk);
        let reason = item.list_reasons_not_ticked().next().unwrap();
        assert!(reason.contains(expected), "{reason}");
    }
}

#[test]
fn younger_than_14_days_is_not_listed() {
    let mut downloads = Downloads::new();
    let file = downloads.write("Downloads/a.dmg", &disk_image());
    let one_day = Duration::from_secs(24 * 60 * 60);
    let long_ago = SystemTime::now() - 400 * one_day;
    let change_date = |date| {
        let file = File::options().write(true).open(&file).unwrap();
        file.set_modified(date).unwrap();
    };
    change_date(long_ago);
    downloads.days_later = 13;
    let plan = downloads.scan();
    assert!(plan.items.is_empty(), "the creation date counts: {plan:?}");
    assert!(plan.notes[0].contains("less than 14 days ago"));
    assert!(!plan.is_incomplete);
    downloads.days_later = 15;
    let item = downloads.find_only();
    assert!(item.last_used.unwrap() > long_ago);
    change_date(SystemTime::now() + 5 * one_day);
    assert!(downloads.scan().items.is_empty(), "the change date counts");
    downloads.days_later = LATER;
    downloads.find_only();
}

#[test]
fn a_file_without_the_name_of_an_installer_is_never_opened() {
    let downloads = Downloads::new();
    let letter = downloads.write("Downloads/letter.pdf", &disk_image());
    downloads.write("Downloads/a.dmg", &disk_image());
    let watched = WatchedPlace::start(&letter);
    assert_eq!(downloads.list_found(), ["Downloads/a.dmg"]);
    watched.assert_never_opened();
}

#[cfg(unix)]
#[test]
fn a_file_that_is_not_on_the_disk_is_never_opened() {
    use std::os::unix::fs::MetadataExt;

    let downloads = Downloads::new();
    let path = downloads.write("Downloads/a.dmg", b"");
    let file = File::create(&path).unwrap();
    file.set_len(1_000_000).unwrap();
    if file.metadata().unwrap().blocks() > 0 {
        return crate::safety::tests::fixtures::report_not_run("no sparse file here");
    }
    let watched = WatchedPlace::start(&path);
    let plan = downloads.scan();
    watched.assert_never_opened();
    assert!(plan.items.is_empty());
    assert!(
        plan.notes[0].contains("not on this disk"),
        "{:?}",
        plan.notes
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_pipe_with_the_name_of_an_installer_is_not_waited_for() {
    let downloads = Downloads::new();
    let path = downloads.write("Downloads/a.dmg", b"");
    crate::test_pipe::replace_by_a_pipe(&path);
    assert!(downloads.scan().items.is_empty());
}

#[test]
fn a_running_appimage_is_left_alone() {
    let mut downloads = Downloads::new();
    let path = downloads.write("Downloads/Editor.AppImage", &app_image());
    let item = downloads.find_only();
    downloads.ask_guard(&item).unwrap();
    downloads.running = Some(vec![MadeUpProgram {
        file: Some(path),
        ..MadeUpProgram::named("Editor")
    }]);
    let running = downloads.find_only();
    assert!(explain_skip(&running).contains("runs from this file"));
    downloads.refuse(&item, "runs from this file");
    downloads.running = None;
    let unknown = downloads.find_only();
    assert!(explain_skip(&unknown).contains("could not be listed"));
    downloads.refuse(&item, "could not be listed");
}

#[test]
fn permanent_items_are_removed_and_not_trashed() {
    let mut downloads = Downloads::new();
    downloads.write("Downloads/a.dmg", &disk_image());
    let shown = downloads.find_only();
    downloads.is_permanent = true;
    let item = downloads.find_only();
    assert_eq!(find_method(&item), Method::Delete);
    downloads.ask_guard(&item).unwrap();
    downloads.refuse(&shown, "changed since it was shown");
}
