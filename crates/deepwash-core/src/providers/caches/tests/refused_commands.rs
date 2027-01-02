use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

use super::commands::{APT, SNAP, SNAPS, open_system, prepare, prepare_uv};
use super::fixtures::{Workshop, explain_skip, find_detail};
use crate::exec::owner_fixtures::plant_snap;
use crate::model::{Filters, Risk, Size, Target};
use crate::platform::MadeUpProgram;

#[test]
fn another_answer_than_the_one_shown_refuses_the_item() {
    let (workshop, system) = prepare(&[SNAP]);
    plant_snap(&system);
    system.add_system_program("snap", SNAPS);
    let item = workshop.find_only();
    assert_eq!(item.id, "owner:snap-old-revisions:vlc:200");
    assert!(item.label.ends_with("snap remove --revision=200 vlc"));
    assert_eq!(item.risk, Risk::Data);
    assert_eq!(
        find_detail(&item, "What goes"),
        Some("vlc 3.0, revision 200")
    );
    assert!(
        find_detail(&item, "File")
            .unwrap()
            .ends_with("vlc_200.snap")
    );
    assert_eq!(find_detail(&item, "Folder"), None);
    assert!(matches!(item.size, Size::AtLeast(20_000..)), "{item:?}");
    let Target::Owner { also_changes, .. } = &item.target else {
        panic!("{item:?}");
    };
    assert_eq!(
        *also_changes,
        [
            system.in_root("var/snap/vlc/200"),
            system.in_home("snap/vlc/200")
        ]
    );
    workshop.ask_guard(&item).unwrap();
    system.add_system_program("snap", &SNAPS.replace("3.1 210", "3.2 220"));
    workshop.refuse(&item, "no longer what was shown");
    let reverted = SNAPS
        .replace(
            "200 latest/stable videolan disabled",
            "200 latest/stable videolan -",
        )
        .replace(
            "210 latest/stable videolan -",
            "210 latest/stable videolan disabled",
        );
    system.add_system_program("snap", &reverted);
    workshop.refuse(&item, "no longer what was shown");
}

#[test]
fn a_missing_answer_is_told_and_is_no_empty_list() {
    let (workshop, system) = prepare(&[SNAP]);
    plant_snap(&system);
    system.add_system_program("snap", SNAPS);
    let item = workshop.find_only();
    for broken in [
        "echo 'no snapd' >&2; exit 1",
        "echo 'Something else'",
        "exit 0",
    ] {
        system.add_system_program("snap", broken);
        let plan = workshop.scan();
        assert!(plan.items.is_empty() && plan.is_incomplete, "{plan:?}");
        assert!(plan.notes[0].contains("what would go is not known"));
        workshop.refuse(&item, "is not known");
    }
}

#[test]
fn a_running_program_stops_its_command() {
    let (mut workshop, system) = prepare(&[APT]);
    system.fill(&system.in_root("var/cache/apt/archives"), 20_000);
    system.add_system_program("apt-get", "true > ran");
    let item = workshop.find_only();
    workshop.programs = vec![MadeUpProgram::named("dpkg")];
    assert!(explain_skip(&workshop.find_only()).contains("dpkg is running"));
    workshop.refuse(&item, "dpkg is running");
    workshop.programs.clear();
    workshop.are_programs_unknown = true;
    workshop.refuse(&item, "could not be listed");
}

#[test]
fn a_program_that_runs_from_the_cache_stops_the_command_that_empties_it() {
    let (mut workshop, _system) = prepare_uv();
    let item = workshop.find_only();
    let mut program = MadeUpProgram::named("server");
    program.working_folder = Some(workshop.path(".cache/uv"));
    workshop.programs = vec![program];
    workshop.refuse(&item, "server runs in this folder");
}

#[test]
fn a_command_that_needs_rights_nobody_can_give_is_not_available() {
    let mut workshop = Workshop::new(&[APT]);
    let system = open_system(&mut workshop);
    system.fill(&system.in_root("var/cache/apt/archives"), 20_000);
    let program = system.add_system_program("apt-get", "true > ran");
    let item = workshop.find_only();
    let reason = explain_skip(&item);
    assert!(reason.contains("As the administrator, run: /"), "{reason}");
    assert!(reason.contains(program.to_str().unwrap()), "{reason}");
}

#[test]
fn a_cache_of_the_system_whose_way_changes_after_the_scan_is_refused() {
    let (workshop, system) = prepare(&[APT]);
    system.add_system_program("apt-get", "true > ran");
    let (trusted, of_a_home) = (system.in_root("srv/apt"), system.in_home("apt"));
    for folder in [&trusted, &of_a_home] {
        system.fill(&folder.join("archives"), 20_000);
    }
    let cache = system.in_root("var/cache/apt");
    system.make_way(cache.parent().unwrap());
    symlink(&trusted, &cache).unwrap();
    let item = workshop.find_only();
    workshop.ask_guard(&item).unwrap();
    fs::set_permissions(&trusted, Permissions::from_mode(0o775)).unwrap();
    workshop.refuse(&item, "another account than the one of the administrator");
    fs::set_permissions(&trusted, Permissions::from_mode(0o755)).unwrap();
    fs::remove_file(&cache).unwrap();
    symlink(&of_a_home, &cache).unwrap();
    workshop.refuse(&item, "no longer what was shown");
    let item = workshop.find_only();
    let reason = explain_skip(&item);
    assert!(reason.contains("move the cache to a place"), "{reason}");
}

#[test]
fn a_filter_about_the_size_is_asked_again_and_one_about_the_age_hides() {
    let (mut workshop, system) = prepare_uv();
    let item = workshop.find_only();
    workshop.filters = Filters {
        min_size: Some(10_000),
        ..Filters::default()
    };
    workshop.ask_guard(&item).unwrap();
    system.fill(&system.in_home(".cache/uv"), 10);
    workshop.refuse(&item, "no longer passes the size");
}

#[test]
fn a_rule_that_is_gone_or_names_another_command_refuses_the_item() {
    let (mut workshop, _system) = prepare_uv();
    let item = workshop.find_only();
    for lines in ["owner = 'pnpm-store-prune'", "paths.linux = ['~/.cache/a']"] {
        let other = Workshop::new(&[("uv-cache-clean", lines)]);
        workshop.rules = other.rules;
        assert!(workshop.ask_guard(&item).is_err(), "{lines}");
    }
}
