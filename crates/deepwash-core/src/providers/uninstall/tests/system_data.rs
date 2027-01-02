use super::fixtures::{TestHome, list_one, make_snap};
use crate::applications::{Application, Identifier, Locked};
use crate::providers::uninstall::{Leftovers, WhenItGoes};
use crate::safety::System;

const FOLDER: &str = "computer/var/snap/draw";

fn find(home: &TestHome) -> Leftovers {
    let draw = make_snap("draw");
    home.find(System::Linux, &draw, &list_one(&draw))
}

fn create_empty(home: &TestHome, folders: &[&str]) {
    for folder in folders {
        home.home.create_folder(&format!("{FOLDER}/{folder}"));
    }
}

#[test]
fn an_empty_folder_of_the_system_goes_too() {
    let home = TestHome::new();
    create_empty(&home, &["common/a/b", "97"]);
    let leftovers = find(&home);
    assert_eq!(leftovers.left_alone, []);
    let found = &leftovers.found[0];
    assert_eq!(found.path, home.home.path(FOLDER));
    assert!(found.is_outside_the_home);
    let goes = WhenItGoes::WithTheApplicationButASnapshotStays { days: 30 };
    assert_eq!(found.goes, goes);
    assert!(found.caution.unwrap().contains("every account"));
}

#[test]
fn files_of_the_system_data_of_a_snap_make_it_stay() {
    for file in ["common/a/b/file", "common/file", "current/file"] {
        let home = TestHome::with(&[&format!("{FOLDER}/{file}")]);
        let leftovers = find(&home);
        assert_eq!(leftovers.found, [], "{file}");
        let reasons = home.read_reasons(&leftovers);
        assert_eq!(reasons[0].0, FOLDER);
        let why = reasons[0].1.replace('\\', "/");
        assert!(why.contains(file), "{why}");
    }
}

#[test]
fn without_a_current_revision_every_folder_of_the_snap_counts() {
    for file in ["97/file", "97/a/b/file", "x3/file", "file"] {
        let home = TestHome::with(&[&format!("{FOLDER}/{file}")]);
        create_empty(&home, &["common"]);
        let leftovers = find(&home);
        assert_eq!(leftovers.found, [], "{file}");
        let why = home.read_reasons(&leftovers)[0].1.replace('\\', "/");
        assert!(why.contains(file), "{why}");
    }
}

#[test]
fn files_of_another_snap_or_of_an_old_revision_say_nothing() {
    let home = TestHome::with(&[
        "computer/var/snap/drawing/common/file",
        "computer/var/snap/draw_work/common/file",
        "computer/var/snap/draw/12/file",
    ]);
    create_empty(&home, &["common", "current"]);
    let leftovers = find(&home);
    assert_eq!(leftovers.left_alone, []);
    assert_eq!(leftovers.found.len(), 1);
}

#[test]
fn a_locked_snap_keeps_its_folder_and_a_gone_one_shows_none() {
    let home = TestHome::new();
    create_empty(&home, &["common", "97"]);
    let draw = Application {
        locked: Some(Locked::NoUninstaller),
        ..make_snap("draw")
    };
    let installed = list_one(&draw);
    let leftovers = home.find(System::Linux, &draw, &installed);
    assert_eq!(leftovers.found, []);
    assert!(leftovers.left_alone[0].why.contains("still there"));
    let nothing = Identifier::SnapName("other".into());
    create_empty(&home, &["../other/common", "../other/97"]);
    let search = home.start_search(System::Linux, &installed).unwrap();
    let remnants = search.find_left_by_what_is_gone(&nothing);
    assert_eq!(remnants.shown, []);
    assert_eq!(remnants.left_alone, []);
    assert!(remnants.caution.contains("may still use it"));
}

#[cfg(unix)]
mod links {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use super::{FOLDER, TestHome, create_empty, find};
    use crate::safety::tests::fixtures::{link_to_folder, report_not_run};

    #[test]
    fn the_current_revision_is_followed_only_inside_the_folder() {
        for (target, is_offered) in [
            ("97", false),
            ("98", true),
            ("99", false),
            ("../elsewhere", false),
        ] {
            let home = TestHome::with(&[&format!("{FOLDER}/97/file")]);
            create_empty(&home, &["98", "../elsewhere"]);
            let link = home.home.path(FOLDER).join("current");
            link_to_folder(std::path::Path::new(target), &link);
            let leftovers = find(&home);
            assert_eq!(!leftovers.found.is_empty(), is_offered, "{target}");
        }
    }

    #[test]
    fn a_link_to_a_revision_that_is_gone_is_no_file_by_itself() {
        let home = TestHome::new();
        create_empty(&home, &["common", "97"]);
        let link = home.home.path(FOLDER).join("current");
        link_to_folder(std::path::Path::new("99"), &link);
        assert_eq!(find(&home).found.len(), 1);
    }

    #[test]
    fn a_folder_that_cannot_be_read_makes_the_snap_stay() {
        for closed in ["", "common", "common/var-lib"] {
            let home = TestHome::new();
            create_empty(&home, &["common/var-lib"]);
            let folder = home.home.path(FOLDER).join(closed);
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o000)).unwrap();
            if fs::read_dir(&folder).is_ok() {
                return report_not_run("this account reads every folder");
            }
            let leftovers = find(&home);
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
            assert_eq!(leftovers.found, [], "{closed}");
            assert!(leftovers.left_alone[0].why.contains("cannot be read"));
        }
    }
}
