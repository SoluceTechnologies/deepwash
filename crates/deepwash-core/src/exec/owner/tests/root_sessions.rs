use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::fixtures::{MadeUpSystem, OLD_PACKAGE, make_folder};
use super::hostile_places::offer;
use super::running::run;
use crate::exec::owner::{OwnerError, OwnerTools};
use crate::model::{OwnerCommand, PassedOn};

const DUMP: &str = "/usr/bin/env > variables";
const DUMP_OF_THE_QUESTION: &str = "/usr/bin/env > variables-of-the-question";

fn act_as_root_with_the_home_of_somebody(system: &MadeUpSystem) -> OwnerTools {
    let mut tools = system.tools();
    tools.is_administrator = true;
    tools.kept = vec![
        ("HOME", "/home/somebody".into()),
        ("LOGNAME", "somebody".into()),
        ("TMPDIR", "/home/somebody/tmp".into()),
        ("USER", "somebody".into()),
    ];
    tools
}

fn expect_root_alone(system: &MadeUpSystem, file: &str) {
    let variables = system.read(file);
    let home = format!("HOME={}", system.in_root("root").display());
    for expected in [home.as_str(), "USER=root", "LOGNAME=root"] {
        let mut lines = variables.lines();
        assert!(lines.any(|line| line == expected), "{variables}");
    }
    for of_somebody in ["somebody", "TMPDIR"] {
        assert!(!variables.contains(of_somebody), "{variables}");
    }
}

fn prepare_pacman() -> MadeUpSystem {
    let system = MadeUpSystem::new();
    system.fill(&system.in_root("var/cache/pacman/pkg"), 10);
    let script =
        format!("[ \"$1\" = --remove ] && exec {DUMP}\n{DUMP_OF_THE_QUESTION}\n{OLD_PACKAGE}");
    system.add_system_program("paccache", &script);
    system
}

fn prepare_nix() -> (MadeUpSystem, OwnerTools) {
    let system = MadeUpSystem::of_the_administrator();
    system.fill(&system.in_root("nix/store"), 10);
    system.add_user_program("nix-collect-garbage", DUMP);
    let tools = act_as_root_with_the_home_of_somebody(&system);
    (system, tools)
}

#[test]
fn a_command_and_a_question_of_root_get_nothing_of_the_account() {
    let system = prepare_pacman();
    let tools = act_as_root_with_the_home_of_somebody(&system);
    let found = offer(&system, &tools, OwnerCommand::PacmanCache);
    assert_eq!(found.why_it_cannot_run, None);
    expect_root_alone(&system, "variables-of-the-question");
    run(&tools, &found.target).unwrap();
    expect_root_alone(&system, "variables");
}

#[test]
fn nothing_is_started_when_the_entry_of_root_is_missing() {
    let system = prepare_pacman();
    let mut tools = act_as_root_with_the_home_of_somebody(&system);
    let target = offer(&system, &tools, OwnerCommand::PacmanCache).target;
    fs::remove_file(system.root.join("variables-of-the-question")).unwrap();
    tools.entry_of_root = None;
    let found = offer(&system, &tools, OwnerCommand::PacmanCache);
    let reason = found.why_it_cannot_run.unwrap();
    assert!(reason.contains("the account entry of root"), "{reason}");
    let error = run(&tools, &target).unwrap_err();
    assert!(matches!(error, OwnerError::NoEntryOfRoot), "{error}");
    assert!(!system.root.join("variables").exists());
    assert!(!system.root.join("variables-of-the-question").exists());
}

#[test]
fn root_never_works_on_another_home_than_the_one_that_is_shown() {
    let other = PathBuf::from("srv/other");
    for (command, program, place) in [
        (OwnerCommand::UvCacheClean, "uv", ".cache/uv"),
        (
            OwnerCommand::PnpmStorePrune,
            "pnpm",
            ".local/share/pnpm/store",
        ),
        (
            OwnerCommand::FlatpakUnusedOfTheUser,
            "flatpak",
            ".local/share/flatpak",
        ),
        (OwnerCommand::NixGarbage, "nix-collect-garbage", ""),
    ] {
        let mut system = MadeUpSystem::of_the_administrator();
        system.fill(&system.in_root("nix/store"), 10);
        system.add_user_program(program, "true > started");
        system.fill(&system.home.join(place), 10);
        let tools = act_as_root_with_the_home_of_somebody(&system);
        assert_eq!(offer(&system, &tools, command).why_it_cannot_run, None);
        system.home = system.root.join(&other);
        system.fill(&system.home.join(place), 10);
        let reason = offer(&system, &tools, command).why_it_cannot_run.unwrap();
        assert!(reason.contains("another home"), "{reason}");
        assert!(reason.contains("'su -'"), "{reason}");
    }
}

#[test]
fn root_reads_no_settings_that_the_account_can_change() {
    let (system, mut tools) = prepare_nix();
    let settings = system.in_root("etc/nix");
    system.make_way(&settings);
    let missing = system.in_root("etc/missing");
    let explain =
        |tools: &OwnerTools| offer(&system, tools, OwnerCommand::NixGarbage).why_it_cannot_run;
    let list = |name: &'static str| {
        let (settings, missing) = (settings.display(), missing.display());
        let value = match name {
            "NIX_CONFIG" => format!("substituters = https://example.org\ninclude {settings}"),
            _ => format!("{missing}:{settings}"),
        };
        vec![PassedOn::new(name, value.into())]
    };
    for name in ["XDG_CONFIG_HOME", "NIX_USER_CONF_FILES", "NIX_CONFIG"] {
        tools.variables = list(name);
        assert_eq!(explain(&tools), None);
        fs::set_permissions(&settings, Permissions::from_mode(0o775)).unwrap();
        let reason = explain(&tools).unwrap();
        assert!(reason.starts_with(name), "{reason}");
        assert!(!reason.contains("example.org"), "{reason}");
        tools.is_administrator = false;
        assert_eq!(explain(&tools), None);
        tools.is_administrator = true;
        make_folder(&settings);
    }
}
