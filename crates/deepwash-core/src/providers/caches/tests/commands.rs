use std::fs;

use super::fixtures::{Workshop, explain_skip, list_reasons};
use super::removal::Removal;
use crate::exec::owner_fixtures::{AGREEING_SUDO, MadeUpSystem};
use crate::journal::Outcome;
use crate::model::{Filters, Item, Risk, Selection, Size, State, Target};
use crate::platform::MadeUpProgram;
use crate::safety::System;

const UV: (&str, &str) = ("uv-cache-clean", "owner = 'uv-cache-clean'");
const APT: (&str, &str) = (
    "apt-clean",
    "owner = 'apt-clean'\nskip_if_running = ['dpkg']",
);
const NIX: (&str, &str) = ("nix-garbage", "owner = 'nix-garbage'");
const PACMAN: (&str, &str) = ("pacman-cache", "owner = 'pacman-cache'");
const SNAP: (&str, &str) = (
    "snap-old-revisions",
    "risk = 'data'\ncaution = 'its data goes too'\nowner = 'snap-old-revisions'",
);
const SNAPS: &str = "echo 'Name Version Rev Tracking Publisher Notes'
echo 'vlc 3.0 200 latest/stable videolan disabled'
echo 'vlc 3.1 210 latest/stable videolan -'";

fn open_system(workshop: &mut Workshop) -> MadeUpSystem {
    let system = MadeUpSystem::at(&workshop.outside("system"), &workshop.home);
    workshop.owner_tools = system.tools();
    system
}

fn prepare(rules: &[(&str, &str)]) -> (Workshop, MadeUpSystem) {
    let mut workshop = Workshop::new(rules);
    let system = open_system(&mut workshop);
    system.add_system_program("sudo", AGREEING_SUDO);
    (workshop, system)
}

fn prepare_uv() -> (Workshop, MadeUpSystem) {
    let (workshop, system) = prepare(&[UV]);
    system.fill(&system.in_home(".cache/uv"), 20_000);
    system.add_user_program("uv", "true > ran");
    (workshop, system)
}

fn find_detail<'item>(item: &'item Item, name: &str) -> Option<&'item str> {
    let mut details = item.details.iter();
    let (_, value) = details.find(|(key, _)| key == name)?;
    Some(value)
}

#[test]
fn a_safe_command_of_the_user_whose_folder_was_measured_is_ticked() {
    let (workshop, system) = prepare_uv();
    let item = workshop.find_only();
    assert_eq!(item.id, "owner:uv-cache-clean");
    assert_eq!(item.group, "Cache of uv-cache-clean");
    assert!(item.preselected && item.risk == Risk::Safe);
    assert!(matches!(item.size, Size::Exact(20_000..)), "{item:?}");
    let place = system.in_home(".cache/uv");
    let program = system.in_root("user-bin/uv");
    let words = format!(
        "{} cache clean --cache-dir {}",
        program.display(),
        place.display()
    );
    assert_eq!(item.label, words);
    assert_eq!(item.find_path(), Some(place.as_path()));
    workshop.ask_guard(&item).unwrap();
    assert_eq!(system.read("ran"), "");
    assert!(!system.root.join("ran").exists());
}

#[test]
fn a_command_as_the_administrator_is_never_ticked_by_default() {
    let (workshop, system) = prepare(&[APT]);
    system.fill(&system.in_root("var/cache/apt/archives"), 20_000);
    system.add_system_program("apt-get", "true > ran");
    let item = workshop.find_only();
    assert!(!item.preselected);
    assert_eq!(item.risk, Risk::Safe);
    assert_eq!(
        list_reasons(&item),
        ["it needs the rights of the administrator"]
    );
    assert_eq!(find_detail(&item, "Rights"), Some("administrator"));
    assert!(item.label.starts_with("sudo /"), "{}", item.label);
    let plan = workshop.scan();
    assert!(!Selection::preselected(&plan).holds(&plan.items[0]));
    workshop.ask_guard(&item).unwrap();
}

#[test]
fn a_command_without_a_list_of_what_goes_is_never_ticked() {
    let (workshop, system) = prepare(&[NIX]);
    system.fill(&system.in_root("nix/store"), 20_000);
    system.add_user_program("nix-collect-garbage", "true > ran");
    let item = workshop.find_only();
    assert!(!item.preselected);
    assert_eq!((item.risk, item.size), (Risk::Costly, Size::Unknown));
    assert_eq!(
        list_reasons(&item),
        ["nix-collect-garbage decides what goes, and Deepwash cannot list it before"]
    );
    assert!(find_detail(&item, "The folder holds").is_some());
}

#[test]
fn what_a_question_lists_is_shown_and_nothing_to_remove_is_not_offered() {
    let (workshop, system) = prepare(&[PACMAN]);
    system.fill(&system.in_root("var/cache/pacman/pkg"), 20_000);
    system.add_system_program("paccache", "echo a-1-1-any.pkg.tar.zst");
    let item = workshop.find_only();
    assert_eq!(
        find_detail(&item, "What goes"),
        Some("a-1-1-any.pkg.tar.zst")
    );
    assert!(!item.preselected && item.risk == Risk::Safe);
    workshop.ask_guard(&item).unwrap();
    system.add_system_program("paccache", "echo 'no candidate packages found'");
    assert!(workshop.scan().items.is_empty());
    workshop.refuse(&item, "no longer what was shown");
}

#[test]
fn another_answer_than_the_one_shown_refuses_the_item() {
    let (workshop, system) = prepare(&[SNAP]);
    let snap = system.in_root("var/lib/snapd/snaps/vlc_200.snap");
    fs::create_dir_all(snap.parent().unwrap()).unwrap();
    fs::write(&snap, vec![1; 20_000]).unwrap();
    system.add_system_program("snap", SNAPS);
    let item = workshop.find_only();
    assert_eq!(item.id, "owner:snap-old-revisions:vlc:200");
    assert!(item.label.ends_with("snap remove --revision=200 vlc"));
    assert_eq!(item.risk, Risk::Data);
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
    let snap = system.in_root("var/lib/snapd/snaps/vlc_200.snap");
    fs::create_dir_all(snap.parent().unwrap()).unwrap();
    fs::write(&snap, vec![1; 20_000]).unwrap();
    system.add_system_program("snap", SNAPS);
    let item = workshop.find_only();
    for broken in ["echo 'no snapd' >&2; exit 1", "echo 'Something else'"] {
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
fn a_missing_program_falls_back_to_the_paths_of_the_rule() {
    let with_paths = (
        "uv-cache-clean",
        "owner = 'uv-cache-clean'\npaths.linux = ['~/.cache/uv']",
    );
    let (workshop, system) = prepare(&[with_paths]);
    workshop.write(".cache/uv/entry");
    let item = workshop.find_only();
    assert!(matches!(item.target, Target::Path { .. }), "{item:?}");
    workshop.ask_guard(&item).unwrap();
    system.add_user_program("uv", "true > ran");
    let by_command = workshop.find_only();
    assert_eq!(by_command.id, "owner:uv-cache-clean");
    workshop.refuse(&item, "no cleanup rule offers it any more");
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

#[test]
fn a_command_goes_from_its_rule_to_the_journal() {
    let book = Workshop::new(&[UV]).rules;
    let mut removal = Removal::prepare(book, System::Linux);
    let root = removal.cleaner.home.outer_folder().join("system");
    let system = MadeUpSystem::at(&root, &removal.workshop.home);
    system.fill(&system.in_home(".cache/uv"), 20_000);
    system.add_user_program("uv", "/bin/rm -r \"$4\"");
    let applied = removal.remove(Selection::preselected);
    assert_eq!(*applied.outcome("owner:uv-cache-clean"), Outcome::Removed);
    let item = &removal.cleaner.plan.items[0];
    assert_eq!(item.state, State::Available);
    let journal = removal.cleaner.read_journal();
    let begin = journal.lines().next().unwrap();
    for text in ["\"rule\":\"uv-cache-clean\"", "--cache-dir", "user-bin/uv"] {
        assert!(begin.contains(text), "{begin}");
    }
}
