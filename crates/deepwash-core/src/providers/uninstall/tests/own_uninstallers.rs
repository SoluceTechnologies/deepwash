use std::sync::Arc;

use super::fixtures::{
    TestHome, list_one, make_bundle, make_flatpak, make_snap, make_store_application,
};
use crate::applications::{Application, Installed, Source};
use crate::safety::System;
use crate::safety::tests::fixtures::GateOptions;
use crate::scan::Walker;

const FAMILY: &str = "Acme.Draw_0123456789abc";
const PACKAGE: &str = "AppData/Local/Packages/Acme.Draw_0123456789abc";
const PROTECTED_FILE: &str = if cfg!(windows) {
    "ext4.vhdx"
} else {
    "keys.kdbx"
};

fn judge(
    home: &TestHome,
    system: System,
    application: &Application,
    installed: &Installed,
    kept: &[&str],
) -> Option<String> {
    let gate = home.home.build_gate(GateOptions {
        keep: kept.iter().map(|place| home.home.path(place)).collect(),
        ..GateOptions::default()
    });
    let walker = Walker::new(Some(1), Arc::clone(&home.mounts)).unwrap();
    let search = home.start_search(system, installed).unwrap();
    let why = search.find_what_forbids_the_removal(application, &gate, &walker);
    why.map(|why| why.replace('\\', "/"))
}

fn install_at(home: &TestHome, place: &str, source: Source, name: &str) -> Application {
    Application {
        place: Some(home.home.path(place)),
        ..Application::new(source, name.into())
    }
}

#[test]
fn an_application_whose_folders_hold_nothing_special_may_go() {
    for (system, application, file) in [
        (System::Linux, make_snap("draw"), "snap/draw/common/file"),
        (
            System::Windows,
            make_store_application(FAMILY),
            &format!("{PACKAGE}/LocalState/file"),
        ),
        (System::Linux, make_snap("new"), "snap/other/file"),
    ] {
        let home = TestHome::with(&[file]);
        let installed = list_one(&application);
        let why = judge(&home, system, &application, &installed, &[]);
        assert_eq!(why, None, "{file}");
    }
}

#[test]
fn a_program_inside_what_its_own_uninstaller_deletes_forbids_the_removal() {
    for (system, application, folder, file) in [
        (System::Linux, make_snap("draw"), "snap/draw", "common/tool"),
        (
            System::Windows,
            make_store_application(FAMILY),
            PACKAGE,
            "LocalCache/tool",
        ),
    ] {
        let place = format!("{folder}/{file}");
        let home = TestHome::with(&[&place]);
        let mut installed = list_one(&application);
        installed.others = vec![install_at(&home, &place, Source::DesktopEntry, "Tool")];
        let why = judge(&home, system, &application, &installed, &[]).unwrap();
        assert!(why.contains(folder) && why.contains("'Tool'"), "{why}");
    }
}

#[test]
fn a_protected_name_at_any_depth_forbids_the_removal() {
    for (system, application, folder) in [
        (System::Linux, make_snap("draw"), "snap/draw"),
        (System::Windows, make_store_application(FAMILY), PACKAGE),
    ] {
        let home = TestHome::with(&[&format!("{folder}/LocalState/disk/{PROTECTED_FILE}")]);
        let whole = list_one(&application);
        let mut partly_read = whole.clone();
        partly_read.readable_traces.clear();
        for installed in [whole, partly_read] {
            let why = judge(&home, system, &application, &installed, &[]).unwrap();
            assert!(why.contains(PROTECTED_FILE), "{why}");
        }
    }
}

#[test]
fn a_kept_folder_that_goes_with_the_application_forbids_the_removal() {
    let home = TestHome::with(&["snap/draw/common/mine/file"]);
    let draw = make_snap("draw");
    let kept = ["snap/draw/common/mine"];
    let why = judge(&home, System::Linux, &draw, &list_one(&draw), &kept);
    assert!(why.unwrap().contains("keep list"));
}

#[test]
fn the_folder_of_the_system_is_asked_about_the_keep_list_only() {
    let home = TestHome::with(&["snap/draw/file"]);
    home.home.create_folder("computer/var/snap/draw/common");
    let draw = make_snap("draw");
    let installed = list_one(&draw);
    let kept = ["computer/var/snap/draw/common"];
    let why = judge(&home, System::Linux, &draw, &installed, &kept);
    assert!(why.unwrap().contains("keep list"));
    let user_data = home.home.path("snap");
    let gate = home.home.build_gate(GateOptions {
        sandbox: Some(user_data.as_os_str()),
        ..GateOptions::default()
    });
    let walker = Walker::new(Some(1), Arc::clone(&home.mounts)).unwrap();
    let search = home.start_search(System::Linux, &installed).unwrap();
    let why = search.find_what_forbids_the_removal(&draw, &gate, &walker);
    assert_eq!(why, None);
}

#[test]
fn what_goes_only_when_it_is_chosen_forbids_nothing() {
    for (system, application, place) in [
        (
            System::MacOs,
            make_bundle("Draw", "com.acme.draw"),
            "Library/Caches/com.acme.draw/tool",
        ),
        (
            System::Linux,
            make_flatpak(true, "org.acme.Draw"),
            ".var/app/org.acme.Draw/tool",
        ),
    ] {
        let home = TestHome::with(&[place]);
        let mut installed = list_one(&application);
        installed.others = vec![install_at(&home, place, Source::DesktopEntry, "Tool")];
        let leftovers = home.find(system, &application, &installed);
        assert_eq!(leftovers.left_alone.len(), 1);
        let why = judge(&home, system, &application, &installed, &[place]);
        assert_eq!(why, None);
    }
}

#[test]
fn a_folder_that_was_not_seen_forbids_the_removal() {
    let draw = make_snap("draw");
    for mounted in ["snap", "snap/draw/common", "computer/var/snap/draw/common"] {
        let mut home = TestHome::with(&[
            "snap/draw/common/file",
            "computer/var/snap/draw/common/file",
        ]);
        home.mount(mounted, true);
        let why = judge(&home, System::Linux, &draw, &list_one(&draw), &[]);
        assert!(why.is_some(), "{mounted}");
    }
    let mut home = TestHome::with(&["snap/other/file"]);
    home.local_data = None;
    let packaged = make_store_application(FAMILY);
    let installed = list_one(&packaged);
    for local_data in [None, Some("AppData/Local".into())] {
        home.local_data = local_data;
        let why = judge(&home, System::Windows, &packaged, &installed, &[]);
        assert!(why.unwrap().contains("LOCALAPPDATA"));
    }
}

#[test]
fn the_reason_for_a_snap_says_what_the_command_deletes_and_how_to_save_it() {
    let home = TestHome::with(&["computer/var/snap/draw/common/file"]);
    let draw = make_snap("draw");
    let why = judge(&home, System::Linux, &draw, &list_one(&draw), &[]).unwrap();
    for part in ["snap save draw", "snap remove draw", "every account"] {
        assert!(why.contains(part), "{part}: {why}");
    }
}

#[cfg(unix)]
#[test]
fn the_protected_folder_of_a_snap_forbids_its_removal() {
    let firefox = make_snap("firefox");
    let home = TestHome::with(&["snap/firefox/common/file"]);
    let installed = list_one(&firefox);
    let why = judge(&home, System::Linux, &firefox, &installed, &[]).unwrap();
    for part in ["never removes", "snap save firefox", "profile"] {
        assert!(why.contains(part), "{part}: {why}");
    }
}
