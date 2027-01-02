use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use super::fixtures::{AGREEING_SUDO, MadeUpSystem, OLD_PACKAGE};
use super::running::run;
use crate::exec::owner::table::TABLE;
use crate::exec::owner::{OwnerError, OwnerFolders, OwnerOffer, OwnerTools};
use crate::model::{CancelToken, OwnerCommand, Target};
use crate::safety::System;

const CACHE: &str = "var/cache/apt";
const ARCHIVES: &str = "var/cache/apt/archives";
const CHANGEABLE: [u32; 5] = [0o775, 0o757, 0o2775, 0o1777, 0o777];

fn prepare_apt() -> MadeUpSystem {
    let system = MadeUpSystem::new();
    system.fill(&system.in_root(ARCHIVES), 10);
    system.add_system_program("sudo", AGREEING_SUDO);
    system.add_system_program("apt-get", "true > started");
    system
}

pub fn offer(system: &MadeUpSystem, tools: &OwnerTools, command: OwnerCommand) -> OwnerOffer {
    let folders = OwnerFolders {
        home: &system.home,
        local_data: &system.home,
    };
    let offers = tools.offer(command, System::CURRENT, &folders, &CancelToken::new());
    let mut offers = offers.unwrap_or_else(|problem| panic!("{command:?}: {problem:?}"));
    assert_eq!(offers.len(), 1);
    offers.remove(0)
}

fn refuse(system: &MadeUpSystem, tools: &OwnerTools, target: &Target) -> String {
    let error = run(tools, target).unwrap_err();
    assert!(matches!(error, OwnerError::PlaceNotTrusted(_)), "{error}");
    assert!(!system.root.join("started").exists());
    error.to_string()
}

fn open_to_others(folder: &Path, mode: u32) {
    fs::set_permissions(folder, Permissions::from_mode(mode)).unwrap();
}

fn lead(cache: &Path, way: &Path) {
    fs::rename(cache, cache.with_extension("old")).unwrap();
    symlink(way, cache).unwrap();
}

fn list_ways_to_another_folder(system: &MadeUpSystem) -> Vec<PathBuf> {
    let trusted = system.in_root("srv/apt");
    system.fill(&trusted.join("archives"), 10);
    let of_somebody = system.in_root("home/somebody");
    system.fill(&of_somebody.join("apt/archives"), 10);
    open_to_others(&of_somebody, 0o775);
    symlink(&trusted, of_somebody.join("back")).unwrap();
    system.fill(&system.in_home("apt/archives"), 10);
    vec![
        trusted,
        of_somebody.join("apt"),
        of_somebody.join("back"),
        of_somebody.join("../../srv/apt"),
        system.in_home("apt"),
    ]
}

#[test]
fn a_cache_of_the_system_behind_a_link_is_never_emptied_as_the_administrator() {
    for number in 0..5 {
        let system = prepare_apt();
        let way = list_ways_to_another_folder(&system).remove(number);
        lead(&system.in_root(CACHE), &way);
        for tools in [system.tools(), system.tools_of_root()] {
            let found = offer(&system, &tools, OwnerCommand::AptClean);
            let reason = found.why_it_cannot_run.unwrap();
            let words = found.target.find_command_line().unwrap().join(" ");
            let expected = format!(
                "'{}' is behind a link, and Deepwash empties a folder as the administrator only at its usual place. Run {words} yourself",
                system.in_root(ARCHIVES).display()
            );
            assert_eq!(reason, expected);
            assert_eq!(refuse(&system, &tools, &found.target), expected);
        }
        let of_the_link = offer(&system, &system.tools(), OwnerCommand::AptClean).target;
        let cache = system.in_root(CACHE);
        fs::remove_file(&cache).unwrap();
        fs::rename(cache.with_extension("old"), &cache).unwrap();
        refuse(&system, &system.tools(), &of_the_link);
    }
}

#[test]
fn a_link_anywhere_on_the_way_is_enough() {
    for folder in ["var", "var/cache", CACHE, ARCHIVES] {
        let system = prepare_apt();
        let folder = system.in_root(folder);
        lead(&folder, &folder.with_extension("old"));
        let found = offer(&system, &system.tools(), OwnerCommand::AptClean);
        let reason = found.why_it_cannot_run.unwrap();
        assert!(reason.contains("is behind a link"), "{reason}");
    }
}

#[test]
fn a_folder_that_others_can_change_keeps_what_is_below_it() {
    for folder in ["var", "var/cache", CACHE, ARCHIVES] {
        let system = prepare_apt();
        let target = system.offer_only(OwnerCommand::AptClean);
        let changeable = system.in_root(folder);
        for mode in CHANGEABLE {
            open_to_others(&changeable, mode);
            let found = offer(&system, &system.tools(), OwnerCommand::AptClean);
            let reason = found.why_it_cannot_run.unwrap();
            let named = format!("can change '{}'", changeable.display());
            assert!(reason.contains(&named), "{mode:o}: {reason}");
            assert!(!reason.contains("Let only"), "{reason}");
            assert_eq!(refuse(&system, &system.tools(), &target), reason);
        }
        open_to_others(&changeable, 0o755);
        run(&system.tools(), &target).unwrap();
        assert!(system.root.join("started").exists());
    }
}

#[test]
fn a_folder_of_another_account_is_not_trusted_whatever_its_mode() {
    let system = prepare_apt();
    let archives = system.in_root(ARCHIVES);
    let mut programs = system.tools().system_programs;
    assert_eq!(programs.find_what_others_can_change(&archives), None);
    programs.administrator += 1;
    let changeable = programs.find_what_others_can_change(&archives);
    assert_eq!(changeable, Some(system.root.clone()));
}

#[test]
fn what_changes_while_sudo_is_asked_is_seen() {
    let system = prepare_apt();
    let cache = system.in_root(CACHE);
    let (shown, moved) = (cache.display(), cache.with_extension("old"));
    let moved = moved.display();
    let target = system.offer_only(OwnerCommand::AptClean);
    for (change, expected) in [
        (format!("/bin/chmod 777 {shown}"), "another account"),
        (
            format!("/bin/chmod 755 {shown}; /bin/mv {shown} {moved}; /bin/ln -s {moved} {shown}"),
            "is behind a link",
        ),
    ] {
        system.add_system_program("sudo", &format!("{change}\n{AGREEING_SUDO}"));
        let reason = refuse(&system, &system.tools(), &target);
        assert!(reason.contains(expected), "{reason}");
        open_to_others(&cache, 0o755);
    }
}

#[test]
fn every_row_for_the_administrator_empties_its_usual_place_only() {
    let rows = TABLE.iter().filter(|row| row.system == System::CURRENT);
    let rows = rows.filter(|row| row.needs_administrator && row.names_its_place());
    let mut checked = 0;
    for row in rows {
        let system = MadeUpSystem::new();
        system.add_system_program("sudo", AGREEING_SUDO);
        system.add_system_program(row.program, OLD_PACKAGE);
        let place = system.in_root(row.empties.write().trim_start_matches('/'));
        system.fill(&place, 10);
        let explain = |tools: &OwnerTools| offer(&system, tools, row.command).why_it_cannot_run;
        for tools in [system.tools(), system.tools_of_root()] {
            assert_eq!(explain(&tools), None, "{row:?}");
            let way = place.ancestors();
            for folder in way.take_while(|folder| *folder != system.root) {
                open_to_others(folder, 0o775);
                let reason = explain(&tools).unwrap();
                assert!(reason.contains(folder.to_str().unwrap()), "{reason}");
                open_to_others(folder, 0o755);
            }
        }
        lead(&place, &place.with_extension("old"));
        for tools in [system.tools(), system.tools_of_root()] {
            let reason = explain(&tools).unwrap();
            assert!(reason.contains("is behind a link"), "{reason}");
        }
        checked += 1;
    }
    assert_eq!(checked, 5);
}

#[test]
fn root_asks_nothing_about_a_folder_that_it_will_not_empty() {
    for is_behind_a_link in [true, false] {
        let system = MadeUpSystem::new();
        let cache = system.in_root("var/cache/pacman/pkg");
        system.fill(&cache, 10);
        system.add_system_program("paccache", &format!("true > asked; {OLD_PACKAGE}"));
        if is_behind_a_link {
            lead(&cache, &cache.with_extension("old"));
        } else {
            open_to_others(&cache, 0o777);
        }
        let found = offer(&system, &system.tools_of_root(), OwnerCommand::PacmanCache);
        assert!(found.why_it_cannot_run.is_some());
        assert!(!system.root.join("asked").exists());
    }
}

#[test]
fn a_person_still_empties_a_folder_that_others_can_change() {
    let system = MadeUpSystem::new();
    let cache = system.in_home(".cache/uv");
    system.fill(&cache, 10);
    system.add_user_program("uv", "true > started");
    open_to_others(&cache, 0o775);
    let found = offer(&system, &system.tools(), OwnerCommand::UvCacheClean);
    assert_eq!(found.why_it_cannot_run, None);
    run(&system.tools(), &found.target).unwrap();
    assert!(system.root.join("started").exists());
}
