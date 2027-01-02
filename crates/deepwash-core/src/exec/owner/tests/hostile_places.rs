use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use super::fixtures::{AGREEING_SUDO, MadeUpSystem, OLD_PACKAGE};
use super::running::run;
use crate::exec::owner::row::OwnerRow;
use crate::exec::owner::table::TABLE;
use crate::exec::owner::{OwnerError, OwnerFolders, OwnerOffer, OwnerTools};
use crate::model::{CancelToken, OwnerCommand, Target};
use crate::safety::System;

const CACHE: &str = "var/cache/apt";
const ARCHIVES: &str = "var/cache/apt/archives";

fn prepare_apt() -> MadeUpSystem {
    let system = MadeUpSystem::new();
    system.fill(&system.in_root(ARCHIVES), 10);
    system.add_system_program("sudo", AGREEING_SUDO);
    system.add_system_program("apt-get", "true > started");
    system
}

fn move_behind_a_link(system: &MadeUpSystem, folder: &Path) {
    let cache = system.in_root(CACHE);
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    fs::rename(&cache, folder).unwrap();
    symlink(folder, &cache).unwrap();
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

#[test]
fn a_cache_behind_a_link_in_a_home_is_not_emptied_as_the_administrator() {
    for is_outside in [true, false] {
        let system = prepare_apt();
        let home = if is_outside {
            system.home.clone()
        } else {
            system.in_root("home/somebody")
        };
        move_behind_a_link(&system, &home.join("apt"));
        system.make_way(&system.in_root("home"));
        open_to_others(&home, 0o775);
        let found = offer(&system, &system.tools(), OwnerCommand::AptClean);
        let reason = found.why_it_cannot_run.unwrap();
        assert!(reason.contains("another account"), "{reason}");
        let place = system.in_root(ARCHIVES);
        assert!(reason.contains(place.to_str().unwrap()), "{reason}");
        let again = refuse(&system, &system.tools(), &found.target);
        if !is_outside {
            let changeable = format!("'{}'", home.display());
            assert!(reason.contains(&changeable), "{reason}");
            assert!(again.contains(&changeable), "{again}");
        }
    }
}

#[test]
fn a_link_that_the_account_can_change_is_refused_wherever_it_leads() {
    let system = prepare_apt();
    move_behind_a_link(&system, &system.in_root("srv/apt"));
    system.make_way(&system.in_root("srv/apt"));
    let found = offer(&system, &system.tools(), OwnerCommand::AptClean);
    assert_eq!(found.why_it_cannot_run, None);
    open_to_others(&system.in_root("var/cache"), 0o777);
    let found = offer(&system, &system.tools(), OwnerCommand::AptClean);
    let reason = found.why_it_cannot_run.unwrap();
    let changeable = format!("'{}'", system.in_root("var/cache").display());
    assert!(reason.contains(&changeable), "{reason}");
}

#[test]
fn a_cache_that_became_changeable_after_the_scan_stays() {
    for folder in ["var", "var/cache", CACHE, ARCHIVES] {
        let system = prepare_apt();
        let target = system.offer_only(OwnerCommand::AptClean);
        for mode in [0o775, 0o757] {
            open_to_others(&system.in_root(folder), mode);
            refuse(&system, &system.tools(), &target);
        }
        open_to_others(&system.in_root(folder), 0o755);
        run(&system.tools(), &target).unwrap();
        assert!(system.root.join("started").exists());
    }
}

#[test]
fn a_right_that_changes_while_sudo_is_asked_is_seen() {
    let system = prepare_apt();
    let open = format!(
        "/bin/chmod 777 {}\n{AGREEING_SUDO}",
        system.in_root(CACHE).display()
    );
    system.add_system_program("sudo", &open);
    let target = system.offer_only(OwnerCommand::AptClean);
    refuse(&system, &system.tools(), &target);
}

fn list_rows_of_root() -> impl Iterator<Item = (&'static OwnerRow, bool)> {
    let rows = TABLE.iter();
    let rows = rows.filter(|row| row.system == System::CURRENT && row.names_its_place());
    rows.flat_map(|row| [(row, true), (row, false)])
        .filter(|(row, is_administrator)| *is_administrator || row.needs_administrator)
}

#[test]
fn every_row_that_names_its_folder_is_refused_to_root_when_others_can_change_the_way() {
    assert!(list_rows_of_root().count() > 10);
    for (row, is_administrator) in list_rows_of_root() {
        let system = MadeUpSystem::of_the_administrator();
        system.add_system_program("sudo", AGREEING_SUDO);
        let below = row.empties.write();
        let below = below.replacen('~', "root", 1);
        let place = system.in_root(below.trim_start_matches('/'));
        system.fill(&place, 10);
        if row.needs_administrator {
            system.add_system_program(row.program, OLD_PACKAGE);
        } else {
            system.add_user_program(row.program, OLD_PACKAGE);
        }
        let mut tools = system.tools();
        tools.is_administrator = is_administrator;
        let explain = || offer(&system, &tools, row.command).why_it_cannot_run;
        assert_eq!(explain(), None, "{row:?}");
        let way = place.ancestors();
        for folder in way.take_while(|folder| *folder != system.root) {
            open_to_others(folder, 0o775);
            let reason = explain().unwrap_or_else(|| panic!("{folder:?}: {row:?}"));
            assert!(reason.contains(folder.to_str().unwrap()), "{reason}");
            open_to_others(folder, 0o755);
        }
    }
}

#[test]
fn root_asks_nothing_about_a_folder_that_others_can_change() {
    let system = MadeUpSystem::of_the_administrator();
    let cache = system.in_root("var/cache/pacman/pkg");
    system.fill(&cache, 10);
    system.add_system_program("paccache", &format!("true > asked; {OLD_PACKAGE}"));
    open_to_others(&cache, 0o777);
    let mut tools = system.tools();
    tools.is_administrator = true;
    let found = offer(&system, &tools, OwnerCommand::PacmanCache);
    assert!(found.why_it_cannot_run.is_some());
    assert!(!system.root.join("asked").exists());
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
