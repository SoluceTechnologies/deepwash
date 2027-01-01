use std::fs;
use std::path::{Path, PathBuf};

use super::fixtures::{TemporaryHome, choose_home, plan_protection};
use super::hostile_file::{HostilePath, expand_home, read_hostile_paths};
use crate::safety::Refusal;
use crate::safety::comparable_path::ComparablePath;
use crate::safety::protected::ProtectedPaths;
use crate::safety::protected::profile_caches::{ProfileCaches, list_profile_caches};
use crate::safety::protected::tables::Tables;
use crate::safety::spelling::check_spelling;
use crate::safety::system::System;

fn name_reason(refusal: &Refusal) -> &'static str {
    match refusal {
        Refusal::NotAbsolute { .. } => "not-absolute",
        Refusal::Traversal { .. } => "traversal",
        Refusal::ControlCharacter { .. } => "control",
        Refusal::AmbiguousName { .. } => "ambiguous",
        Refusal::OtherShare { .. } => "share",
        Refusal::Protected { .. } => "protected",
        _ => "something else",
    }
}

fn is_strictly_below_its_row(hostile: &HostilePath) -> bool {
    let row = expand_home(hostile.row, choose_home(hostile.system));
    let compare = |path: PathBuf| ComparablePath::new(hostile.system, &path);
    compare(row.into()).is_above(&compare(hostile.build_path()))
}

fn is_written_for(system: System, folder: &Path) -> bool {
    let foreign_separator = if system == System::Windows { '/' } else { '\\' };
    !folder.to_string_lossy().contains(foreign_separator)
}

fn check_refusal(hostile: &HostilePath, protection: &ProtectedPaths) {
    let path = hostile.build_path();
    let refusal = check_spelling(hostile.system, &path)
        .and_then(|()| protection.check_path(&path))
        .expect_err(&format!("{hostile:?} must be refused"));
    assert_eq!(name_reason(&refusal), hostile.reason, "{hostile:?}");
    let Refusal::Protected {
        folder, overlap, ..
    } = &refusal
    else {
        return;
    };
    let is_expected = hostile.is_meant_for(folder, *overlap);
    assert!(is_expected, "{hostile:?}: {refusal}");
    let is_readable = hostile.row == "root" || is_written_for(hostile.system, folder);
    assert!(is_readable, "{hostile:?}: {refusal}");
}

#[test]
fn every_hostile_path_is_refused_by_the_row_it_is_meant_for() {
    let hostile_paths = read_hostile_paths();
    assert!(hostile_paths.len() >= 60);
    for system in [System::Linux, System::MacOs, System::Windows] {
        let protection = plan_protection(system, choose_home(system));
        let own_paths = hostile_paths.iter();
        for hostile in own_paths.filter(|hostile| hostile.system == system) {
            check_refusal(hostile, &protection);
        }
    }
}

fn list_rows_without_a_line(system: System, hostile_paths: &[HostilePath]) -> Vec<String> {
    let tables = Tables::of(system);
    let compare = |path: &Path| ComparablePath::new(system, path);
    let is_tested = |accept: &dyn Fn(&HostilePath) -> bool| {
        let mut own_paths = hostile_paths.iter();
        own_paths.any(|hostile| hostile.system == system && accept(hostile))
    };
    let home_rows = tables.list_home_subtrees();
    let subtrees = home_rows
        .iter()
        .map(|row| format!("~/{row}"))
        .chain(tables.subtrees.iter().map(ToString::to_string))
        .filter(|row| !is_tested(&|line| line.row == row && is_strictly_below_its_row(line)));
    let names = tables
        .list_names_protected_anywhere()
        .into_iter()
        .filter(|name| !is_tested(&|line| line.row == *name));
    let exact = tables
        .exact
        .iter()
        .filter(|row| !is_tested(&|line| compare(&line.build_path()) == compare(Path::new(row))));
    subtrees
        .chain(names.map(ToString::to_string))
        .chain(exact.map(ToString::to_string))
        .collect()
}

#[test]
fn every_row_has_a_hostile_path() {
    let hostile_paths = read_hostile_paths();
    for system in [System::Linux, System::MacOs, System::Windows] {
        let missing_rows = list_rows_without_a_line(system, &hostile_paths);
        assert!(missing_rows.is_empty(), "{system:?}: {missing_rows:#?}");
    }
}

fn name_data_beside(caches: &ProfileCaches) -> &'static str {
    if caches.caches.contains(&"*/cache2") {
        "a1b2c3d4.default/cookies.sqlite"
    } else if caches.caches.contains(&"*/Cache") {
        "Default/Cookies"
    } else {
        "WebKit/CacheStorage"
    }
}

#[test]
fn every_folder_with_openings_has_a_hostile_path() {
    let hostile_paths = read_hostile_paths();
    for system in [System::Linux, System::MacOs, System::Windows] {
        for caches in list_profile_caches(system) {
            let folder = format!("{}/{}", caches.profiles, caches.folder);
            let folder = folder.trim_end_matches('/');
            let row = format!("~/{}", caches.profiles);
            let data = name_data_beside(caches);
            let mut own_paths = hostile_paths.iter();
            let is_tested = own_paths.any(|hostile| {
                hostile.system == system
                    && hostile.row == row
                    && hostile.is_listed_below(folder, data)
            });
            assert!(is_tested, "{system:?} {folder}");
        }
    }
}

fn create_if_possible(path: &Path) -> bool {
    let without_a_last_separator: PathBuf = path.components().collect();
    fs::create_dir_all(without_a_last_separator).is_ok()
}

#[test]
fn hostile_paths_that_exist_in_the_home_are_refused_by_the_gate() {
    let mut checked_lines = 0;
    for line in read_hostile_paths().chunk_by(HostilePath::is_on_the_line_of) {
        let hostile = &line[0];
        let is_for_here = hostile.system == System::CURRENT && hostile.reason == "protected";
        if !is_for_here || !hostile.is_inside_home() || hostile.row.contains("deepwash") {
            continue;
        }
        let home = TemporaryHome::new();
        let locate =
            |hostile: &HostilePath| hostile.build_path_below(home.dirs.home.to_str().unwrap());
        let mut paths: Vec<_> = line.iter().map(locate).collect();
        paths.retain(|path| create_if_possible(path));
        let gate = home.open_gate();
        for path in &paths {
            let refusal = gate.check(&home.describe(path)).unwrap_err();
            assert_eq!(name_reason(&refusal), "protected", "{path:?}: {refusal}");
        }
        checked_lines += usize::from(!paths.is_empty());
    }
    assert!(checked_lines > 90, "{checked_lines}");
}
