use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::fixtures::{TestHome, list_one, make_bundle, make_flatpak, make_snap};
use crate::providers::privacy_of_macos::is_refused_by_the_privacy_settings;
use crate::providers::uninstall::LeftoverKind;
use crate::safety::System;
use crate::safety::tests::fixtures::{link_to_folder, report_not_run};

#[test]
fn a_link_among_the_leftovers_is_offered_as_a_link() {
    let home = TestHome::with(&["Documents/drawings/file", ".var/app/other/file"]);
    for (identifier, target) in [
        ("org.acme.Draw", "Documents/drawings"),
        ("org.acme.Broken", "gone"),
    ] {
        let link = format!(".var/app/{identifier}");
        link_to_folder(&home.home.path(target), &home.home.path(&link));
        let application = make_flatpak(true, identifier);
        let found = home.list(System::Linux, &application, &list_one(&application));
        assert_eq!(found, [(link, LeftoverKind::Data)]);
    }
}

#[test]
fn nothing_behind_a_link_is_offered() {
    let home = TestHome::with(&[
        "Documents/draw/cache/file",
        "disk/Caches/com.acme.draw/file",
        ".var/app/other/file",
        "Library/file",
    ]);
    let application = make_flatpak(true, "org.acme.Draw");
    link_to_folder(
        &home.home.path("Documents/draw"),
        &home.home.path(".var/app/org.acme.Draw"),
    );
    let installed = list_one(&application);
    let found = home.list(System::Linux, &application, &installed);
    let link = ".var/app/org.acme.Draw".to_string();
    assert_eq!(found, [(link, LeftoverKind::Data)]);
    link_to_folder(
        &home.home.path("disk/Caches"),
        &home.home.path("Library/Caches"),
    );
    let draw = make_bundle("Draw", "com.acme.draw");
    let leftovers = home.find(System::MacOs, &draw, &list_one(&draw));
    assert_eq!(leftovers.found, []);
    let reasons = home.read_reasons(&leftovers);
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons[0].0, "Library/Caches");
    assert!(reasons[0].1.contains("is a link"));
}

#[test]
fn a_folder_that_cannot_be_read_is_told_and_keeps_the_others() {
    let home = TestHome::with(&[
        "Library/Caches/com.acme.draw/file",
        "Library/WebKit/com.acme.draw/file",
    ]);
    let closed = home.home.path("Library/WebKit");
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&closed).is_ok() {
        return report_not_run("this account reads every folder");
    }
    let draw = make_bundle("Draw", "com.acme.draw");
    let leftovers = home.find(System::MacOs, &draw, &list_one(&draw));
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(leftovers.found.len(), 1);
    let reasons = home.read_reasons(&leftovers);
    assert_eq!(reasons.len(), 1);
    assert!(reasons[0].1.contains("cannot be read"));
}

#[test]
fn without_full_disk_access_the_folders_of_other_applications_are_named_and_never_entered() {
    let mut home = TestHome::with(&[
        "Library/Containers/com.acme.draw/Data/notes",
        "Library/Group Containers/group.com.acme.draw/notes",
        "Library/Caches/com.acme.draw/file",
    ]);
    let draw = make_bundle("Draw", "com.acme.draw");
    let installed = list_one(&draw);
    assert_eq!(home.list(System::MacOs, &draw, &installed).len(), 2);
    home.has_full_disk_access = false;
    let places = ["Library/Containers", "Library/Group Containers"];
    let leftovers = home.find(System::MacOs, &draw, &installed);
    let found = [("Library/Caches/com.acme.draw".into(), LeftoverKind::Cache)];
    assert_eq!(home.shorten_all(&leftovers), found);
    let reasons = home.read_reasons(&leftovers);
    for place in places {
        let reason = reasons.iter().find(|(path, _)| path == place);
        assert!(
            reason.unwrap().1.contains("Full Disk Access"),
            "{reasons:?}"
        );
    }
}

#[test]
fn only_the_privacy_settings_of_macos_ask_for_a_permission() {
    let (not_permitted, no_rights) = (1, 13);
    for (code, system, expected) in [
        (not_permitted, System::MacOs, true),
        (no_rights, System::MacOs, false),
        (not_permitted, System::Linux, false),
    ] {
        let error = std::io::Error::from_raw_os_error(code);
        let answer = is_refused_by_the_privacy_settings(&error, system);
        assert_eq!(answer, expected, "{code} {system:?}");
    }
}

#[test]
fn a_home_behind_a_link_to_a_server_is_never_asked() {
    let mut home = TestHome::with(&["server/home/snap/draw/file"]);
    home.mount("server", true);
    let link = home.home.path("link");
    link_to_folder(&home.home.path("server/home"), &link);
    home.home.dirs.home = link;
    let draw = make_snap("draw");
    let installed = list_one(&draw);
    let problem = home.start_search(System::Linux, &installed).err();
    assert!(problem.unwrap().why.contains("on a server"));
}

#[test]
fn a_link_that_goes_with_its_application_is_never_offered() {
    let home = TestHome::with(&["Documents/drawings/file", "snap/other/file"]);
    let target = home.home.path("Documents/drawings");
    link_to_folder(&target, &home.home.path("snap/draw"));
    let draw = make_snap("draw");
    let leftovers = home.find(System::Linux, &draw, &list_one(&draw));
    assert_eq!(leftovers.found, []);
    assert!(home.read_reasons(&leftovers)[0].1.contains("is a link"));
}
