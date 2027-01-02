use std::path::Path;

use super::fixtures::{TemporaryHome, link_to_folder, locate_usual_dirs};
use super::hostile_file::read_hostile_paths;
use crate::platform::metadata;
use crate::safety::Refusal;
use crate::safety::comparable_path::ComparablePath;
use crate::safety::disk_place::DiskPlace;
use crate::safety::forbidden_folder::Overlap;
use crate::safety::protected::ProtectedPaths;
use crate::safety::protected::every_home::EveryHome;
use crate::safety::system::System;

const FOLDERS_OF_HOMES: [(System, &str, &str); 3] = [
    (System::Linux, "/", "/home/someone"),
    (System::MacOs, "/", "/Users/Someone"),
    (System::Windows, r"C:\", r"C:\Users\Some One"),
];

fn plan_without_account(system: System, variable_home: &str) -> ProtectedPaths {
    let dirs = locate_usual_dirs(system, variable_home);
    ProtectedPaths::plan(system, &dirs, None, &|_| None)
}

#[test]
fn every_home_row_protects_people_without_an_account_entry() {
    let hostile_paths = read_hostile_paths();
    for (system, variable_home, home) in FOLDERS_OF_HOMES {
        let protection = plan_without_account(system, variable_home);
        let mut checked_paths = 0;
        for hostile in &hostile_paths {
            let is_meant_for_a_home = hostile.system == system && hostile.is_inside_home();
            if !is_meant_for_a_home || hostile.reason != "protected" {
                continue;
            }
            if hostile.is_the_cache_of_deepwash() {
                continue;
            }
            let path = hostile.build_path_below(home);
            let outcome = protection.check_path(&path);
            assert!(outcome.is_err(), "{}", path.display());
            checked_paths += 1;
        }
        assert!(checked_paths > 40, "{system:?} {checked_paths}");
    }
}

#[test]
fn projects_in_any_home_stay_usable() {
    for (system, variable_home, home) in FOLDERS_OF_HOMES {
        let protection = plan_without_account(system, variable_home);
        for below in ["projects/app/target", "projects/app", ".cache/pip"] {
            let path = format!("{home}/{below}");
            let outcome = protection.check_path(Path::new(&path));
            assert!(outcome.is_ok(), "{outcome:?}");
        }
    }
}

#[test]
fn a_refusal_names_the_folder_of_the_right_person() {
    let protection = plan_without_account(System::Windows, r"D:\odd");
    let path = Path::new(r"C:\Users\Jane Doe\AppData\Roaming\Mozilla\Firefox");
    let Err(Refusal::Protected {
        folder, overlap, ..
    }) = protection.check_path(path)
    else {
        panic!("the profile must be protected");
    };
    assert_eq!(overlap, Overlap::Inside);
    assert_eq!(
        folder.to_str(),
        Some(r"C:\Users\Jane Doe\AppData\Roaming\Mozilla")
    );
}

#[test]
fn rows_of_a_home_at_the_top_of_the_disk_are_written_without_a_double_separator() {
    for (system, home, path, expected) in [
        (System::Linux, "/", "/.mozilla/x", "/.mozilla"),
        (
            System::Windows,
            r"C:\",
            r"C:\.password-store\x",
            r"C:\.password-store",
        ),
    ] {
        let protection = plan_without_account(system, home);
        let refusal = protection.check_path(Path::new(path)).unwrap_err();
        assert!(
            matches!(&refusal, Refusal::Protected { folder, .. } if folder.to_str() == Some(expected)),
            "{refusal}"
        );
    }
}

#[test]
fn homes_behind_a_link_or_another_name_are_protected() {
    let home = TemporaryHome::new();
    let real_homes = home.create_folder("disk/homes");
    let store = home.create_folder("disk/homes/someone/.password-store/work");
    let project = home.create_folder("disk/homes/someone/projects/app");
    let folder_of_homes = home.path("homes");
    link_to_folder(&real_homes, &folder_of_homes);
    let mut every_home = EveryHome::new(System::CURRENT, folder_of_homes);
    every_home.learn_from_disk();

    let find = |path: &Path| {
        every_home.find_overlap_by_path(path, &ComparablePath::new(System::CURRENT, path), None)
    };
    assert!(find(&store).is_some());
    assert!(find(&project).is_none());

    let observe = |path: &Path| DiskPlace::observe(path, &metadata(path).unwrap()).unwrap();
    let find_on_disk = |path: &Path| every_home.find_overlap_on_disk(path, &observe(path), None);
    assert!(find_on_disk(&store).is_some());
    assert!(find_on_disk(&project).is_none());
}

#[test]
fn only_what_is_inside_a_row_of_the_open_home_is_lifted() {
    let open_home = ["home", "me"].map(String::from);
    let every_home = EveryHome::new(System::Linux, "/home".into());
    let find = |path: &str| {
        let path = Path::new(path);
        let item = ComparablePath::new(System::Linux, path);
        let found = every_home.find_overlap_by_path(path, &item, Some(&open_home));
        found.map(|(_, overlap)| overlap)
    };
    assert_eq!(find("/home/me/.config/chromium/Default/Cache"), None);
    assert_eq!(find("/home/me/.config/chromium"), Some(Overlap::Same));
    assert_eq!(find("/home/me/.config"), Some(Overlap::Holds));
    assert_eq!(find("/home/me/Cache"), Some(Overlap::DirectlyInside));
    for other in ["other", "ME", "me2"] {
        let path = format!("/home/{other}/.config/chromium/Default/Cache");
        assert_eq!(find(&path), Some(Overlap::Inside), "{other}");
    }
}
