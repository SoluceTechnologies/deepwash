use std::fs;
use std::sync::Arc;

use super::fixtures::{MadeUpSystem, read_words};
use crate::exec::owner::{OwnerError, OwnerTools, run_owner_command};
use crate::model::{CancelToken, Item, OwnerCommand, Size, Target};
use crate::safety::Cleared;
use crate::safety::tests::fixtures::{
    AgreeingGuard, TemporaryHome, create_mount_table, describe_command,
};
use crate::scan::Walker;

pub fn clear(target: &Target) -> Cleared {
    let home = TemporaryHome::new();
    let Target::Owner { command, .. } = target else {
        panic!("{target:?}");
    };
    let item = Item {
        tool: command.belongs_to(),
        ..describe_command(target.clone())
    };
    let gate = home.open_gate();
    let gate = gate.with_guard(item.tool, Arc::new(AgreeingGuard));
    gate.check_owner(&item).unwrap()
}

pub fn run(tools: &OwnerTools, target: &Target) -> Result<Size, OwnerError> {
    let walker = Walker::new(Some(2), create_mount_table(&[])).unwrap();
    run_owner_command(clear(target), tools, &walker, &CancelToken::new()).map(|ran| ran.freed)
}

pub fn prepare_uv(script: &str) -> MadeUpSystem {
    let system = MadeUpSystem::new();
    system.fill(&system.in_home(".cache/uv"), 40_000);
    system.add_user_program("uv", script);
    system
}

#[test]
fn the_command_line_shown_is_the_one_that_runs() {
    let system = prepare_uv("printf '%s\\n' \"$0\" \"$@\" > ran");
    let target = system.offer_only(OwnerCommand::UvCacheClean);
    run(&system.tools(), &target).unwrap();
    let ran = system.read("ran");
    let ran: Vec<&str> = ran.lines().collect();
    assert_eq!(ran, read_words(&target));
    let place = system.in_home(".cache/uv");
    assert_eq!(
        ran[1..],
        ["cache", "clean", "--cache-dir", place.to_str().unwrap()]
    );
}

#[test]
fn another_command_line_than_the_one_shown_does_not_run() {
    let system = prepare_uv("true > ran");
    let mut target = system.offer_only(OwnerCommand::UvCacheClean);
    let Target::Owner { command_line, .. } = &mut target else {
        panic!("{target:?}");
    };
    command_line.push("--force".into());
    let error = run(&system.tools(), &target).unwrap_err();
    assert!(matches!(error, OwnerError::Changed), "{error}");
    assert!(!system.root.join("ran").exists());
}

#[test]
fn the_freed_size_is_measured_before_and_after() {
    let system = prepare_uv("/bin/rm -r \"$4\"; echo 'Removed 9 TB'");
    let target = system.offer_only(OwnerCommand::UvCacheClean);
    let freed = run(&system.tools(), &target).unwrap();
    assert!(!system.in_home(".cache/uv").exists());
    let Size::Exact(freed) = freed else {
        panic!("{freed:?}");
    };
    assert!((40_000..100_000).contains(&freed), "{freed}");
}

#[test]
fn a_command_that_removes_nothing_frees_nothing() {
    let system = prepare_uv("exit 0");
    let target = system.offer_only(OwnerCommand::UvCacheClean);
    assert_eq!(run(&system.tools(), &target).unwrap(), Size::Exact(0));
}

#[test]
fn a_failed_command_says_its_last_lines_cleaned() {
    let system = prepare_uv("echo first; printf 'the cache is \\033[31mlocked\\n' >&2; exit 2");
    let target = system.offer_only(OwnerCommand::UvCacheClean);
    let error = run(&system.tools(), &target).unwrap_err();
    assert_eq!(
        error.to_string(),
        "uv failed with code 2. Its last words: the cache is \u{fffd}[31mlocked"
    );
}

#[test]
fn a_command_gets_no_variable_of_the_person_but_those_of_its_row() {
    let system = MadeUpSystem::new();
    system.fill(&system.in_home(".local/share/flatpak"), 10);
    system.add_user_program("flatpak", "/usr/bin/env > variables; pwd > folder");
    let target = system.offer_only(OwnerCommand::FlatpakUnusedOfTheUser);
    run(&system.tools(), &target).unwrap();
    let variables = system.read("variables");
    let place = system.in_home(".local/share/flatpak");
    let pinned = format!("FLATPAK_USER_DIR={}", place.display());
    assert!(variables.lines().any(|line| line == pinned), "{variables}");
    assert_eq!(read_words(&target)[0], pinned);
    assert!(!variables.contains("CARGO"), "{variables}");
    assert_eq!(system.read("folder").trim(), system.root.to_str().unwrap());
}

#[test]
fn what_a_command_frees_elsewhere_makes_its_size_a_lower_bound() {
    let system = MadeUpSystem::new();
    let store = system.in_home(".local/share/pnpm/store");
    system.fill(&store, 30_000);
    system.add_user_program("pnpm", "/bin/rm \"${1#*=}/package\"");
    let target = system.offer_only(OwnerCommand::PnpmStorePrune);
    let freed = run(&system.tools(), &target).unwrap();
    assert!(matches!(freed, Size::AtLeast(30_000..)), "{freed:?}");
}

#[test]
fn a_command_whose_folder_was_replaced_by_a_link_is_another_one() {
    let system = prepare_uv("true > ran");
    let shown = system.offer_only(OwnerCommand::UvCacheClean);
    let cache = system.in_home(".cache/uv");
    fs::rename(&cache, system.in_home("moved")).unwrap();
    std::os::unix::fs::symlink(system.in_home("moved"), &cache).unwrap();
    assert_ne!(system.offer_only(OwnerCommand::UvCacheClean), shown);
}
