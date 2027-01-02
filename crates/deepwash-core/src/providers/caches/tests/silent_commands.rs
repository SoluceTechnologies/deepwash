use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

use super::commands::{APT, NIX, PACMAN, SNAP, SNAPS, UV, prepare};
use super::fixtures::{Workshop, find_detail};
use crate::exec::owner_fixtures::{MadeUpSystem, keep_in_the_cache_of_snap, plant_snap};
use crate::model::Size;

fn expect_a_note(workshop: &Workshop, expected: &[&str]) {
    let plan = workshop.scan();
    assert!(plan.items.is_empty() && plan.is_incomplete, "{plan:?}");
    assert_eq!(plan.notes.len(), 1, "{:?}", plan.notes);
    for text in expected {
        assert!(plan.notes[0].contains(text), "{text}: {}", plan.notes[0]);
    }
}

fn expect_silence(workshop: &Workshop) {
    let plan = workshop.scan();
    assert!(plan.items.is_empty() && plan.notes.is_empty(), "{plan:?}");
    assert!(!plan.is_incomplete);
}

#[test]
fn a_snap_that_the_cache_of_snap_holds_too_is_offered() {
    let (workshop, system) = prepare(&[SNAP]);
    let snap = plant_snap(&system);
    keep_in_the_cache_of_snap(&system, &snap);
    system.add_system_program("snap", SNAPS);
    let item = workshop.find_only();
    assert_eq!(item.id, "owner:snap-old-revisions:vlc:200");
    assert_eq!(item.size, Size::AtLeast(0));
    let held = find_detail(&item, "Also held elsewhere").unwrap();
    assert!(held.starts_with("20.5 KB"), "{held}");
    workshop.ask_guard(&item).unwrap();
}

#[test]
fn a_cache_whose_files_are_all_used_elsewhere_is_offered() {
    let (workshop, system) = prepare(&[UV]);
    let cache = system.in_home(".cache/uv");
    system.fill(&cache, 20_000);
    fs::hard_link(cache.join("package"), system.in_home("used")).unwrap();
    system.add_user_program("uv", "exit 0");
    let held = workshop.find_only();
    assert!(find_detail(&held, "Also held elsewhere").is_some());
}

#[test]
fn a_program_without_its_usual_folder_says_so() {
    let (workshop, system) = prepare(&[NIX]);
    system.add_user_program("nix-collect-garbage", "true > ran");
    let store = system.in_root("nix/store");
    let store = format!("'{}' does not exist", store.display());
    expect_a_note(&workshop, &["Cache of nix-garbage: ", &store]);
    let (workshop, system) = prepare(&[PACMAN]);
    system.add_system_program("paccache", "true > ran");
    expect_a_note(&workshop, &["var/cache/pacman/pkg' does not exist"]);
    assert!(!system.root.join("ran").exists());
}

#[test]
fn a_program_that_never_filled_its_folder_in_the_home_is_not_mentioned() {
    for (rule, program) in [
        (UV, "uv"),
        (("pnpm", "owner = 'pnpm-store-prune'"), "pnpm"),
        (("flatpak", "owner = 'flatpak-unused-user'"), "flatpak"),
    ] {
        let (workshop, system) = prepare(&[rule]);
        system.add_user_program(program, "true > ran");
        expect_silence(&workshop);
        fs::create_dir_all(system.in_home(".local/share")).unwrap();
        fs::create_dir_all(system.in_home(".cache")).unwrap();
        expect_silence(&workshop);
        assert!(!system.root.join("ran").exists());
    }
}

#[test]
fn a_program_that_is_not_installed_is_not_mentioned() {
    let (workshop, system) = prepare(&[NIX, APT, UV, PACMAN, SNAP]);
    expect_silence(&workshop);
    system.fill(&system.in_root("var/cache/apt/archives"), 20_000);
    system.fill(&system.in_home(".cache/uv"), 20_000);
    expect_silence(&workshop);
}

#[test]
fn a_program_that_others_may_change_says_why_it_is_not_started() {
    let (workshop, system) = prepare(&[APT]);
    let program = system.add_system_program("apt-get", "true > ran");
    fs::set_permissions(&program, Permissions::from_mode(0o775)).unwrap();
    expect_silence(&workshop);
    system.fill(&system.in_root("var/cache/apt/archives"), 20_000);
    let named = program.display().to_string();
    expect_a_note(&workshop, &[&named, "another account"]);
}

#[test]
fn root_is_told_that_a_command_of_a_person_belongs_to_their_account() {
    let pnpm = ("pnpm", "owner = 'pnpm-store-prune'");
    let with_paths = (
        "uv-cache-clean",
        "owner = 'uv-cache-clean'\npaths.linux = ['~/.cache/uv']",
    );
    for (rule, program, place) in [
        (with_paths, "uv", ".cache/uv"),
        (pnpm, "pnpm", ".local/share/pnpm/store"),
    ] {
        let (mut workshop, system) = prepare(&[rule]);
        system.add_user_program(program, "true > ran");
        let of_the_person = workshop.owner_tools.clone();
        workshop.owner_tools = system.tools_of_root();
        expect_silence(&workshop);
        system.fill(&system.in_home(place), 20_000);
        expect_a_note(&workshop, &[rule.0, "only from their own account"]);
        workshop.owner_tools = of_the_person;
        let item = workshop.find_only();
        workshop.ask_guard(&item).unwrap();
        workshop.owner_tools = system.tools_of_root();
        workshop.refuse(&item, "only from their own account");
        assert!(!system.root.join("ran").exists());
    }
}

#[test]
fn a_program_outside_the_folders_of_the_system_says_why_it_is_not_started() {
    let (workshop, system) = prepare(&[APT]);
    system.fill(&system.in_root("var/cache/apt/archives"), 20_000);
    let program = system.add_user_program("apt-get", "true > ran");
    let named = program.display().to_string();
    expect_a_note(&workshop, &[&named, "/usr/bin"]);
    assert!(!system.root.join("ran").exists());
}

fn add_snaps(system: &MadeUpSystem, lines: &[&str]) {
    let lines = lines.iter().map(|line| format!("\necho '{line}'"));
    let title = "echo 'Name Version Rev Tracking Publisher Notes'";
    let script = format!("{title}{}", lines.collect::<String>());
    system.add_system_program("snap", &script);
}

#[test]
fn a_revision_without_its_file_is_named() {
    let (workshop, system) = prepare(&[SNAP]);
    fs::rename(
        plant_snap(&system),
        system.in_root("var/lib/snapd/snaps/vlc_210.snap"),
    )
    .unwrap();
    system.add_system_program("snap", SNAPS);
    expect_a_note(&workshop, &["vlc 3.0, revision 200", "does not exist"]);
}

#[test]
fn an_old_revision_that_deepwash_leaves_alone_is_named() {
    let (workshop, system) = prepare(&[SNAP]);
    plant_snap(&system);
    for (lines, expected) in [
        (
            [
                "gimp 2.10 400 latest/stable snapcrafters -",
                "gimp 3.0 480 latest/stable snapcrafters disabled",
            ],
            "gimp 3.0, revision 480: it is newer than the one in use",
        ),
        (
            [
                "vlc 3.0 200 latest/stable videolan disabled",
                "code 1.9 7 latest/stable vscode classic",
            ],
            "vlc 3.0, revision 200: no revision of this program is in use",
        ),
        (
            ["mine 1.0 x1 - - disabled", "mine 1.1 x2 - - -"],
            "mine 1.0, revision x1: it was installed from a file",
        ),
    ] {
        add_snaps(&system, &lines);
        let plan = workshop.scan();
        assert!(plan.items.is_empty() && !plan.is_incomplete, "{plan:?}");
        assert!(plan.notes[0].contains(expected), "{:?}", plan.notes);
    }
}

#[test]
fn clear_answers_that_nothing_goes_are_silent() {
    let (workshop, system) = prepare(&[SNAP, PACMAN]);
    plant_snap(&system);
    add_snaps(&system, &["vlc 3.0 200 latest/stable videolan -"]);
    system.fill(&system.in_root("var/cache/pacman/pkg"), 20_000);
    system.add_system_program(
        "paccache",
        "echo '==> no candidate packages found for pruning'",
    );
    expect_silence(&workshop);
}

#[test]
fn a_folder_above_that_leads_nowhere_says_so() {
    let (workshop, system) = prepare(&[UV]);
    system.add_user_program("uv", "exit 0");
    symlink(system.in_home("gone"), system.in_home(".cache")).unwrap();
    expect_a_note(&workshop, &[".cache/uv' does not exist"]);
}

#[test]
fn a_folder_that_leads_nowhere_is_a_missing_one() {
    let (workshop, system) = prepare(&[UV]);
    system.add_user_program("uv", "exit 0");
    fs::create_dir_all(system.in_home(".cache")).unwrap();
    symlink(system.in_home("gone"), system.in_home(".cache/uv")).unwrap();
    expect_a_note(&workshop, &[".cache/uv' does not exist"]);
}
