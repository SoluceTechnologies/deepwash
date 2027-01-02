use super::fixtures::{AGREEING_SUDO, MadeUpSystem, REFUSING_SUDO, make_folder, read_words};
use super::running::run;
use crate::exec::owner::{OwnerError, RightsError};
use crate::model::{OwnerCommand, Size, Target};

fn prepare(sudo: &str) -> MadeUpSystem {
    let system = MadeUpSystem::new();
    system.fill(&system.in_root("var/cache/apt/archives"), 30_000);
    system.add_system_program("apt-get", "true > started; /bin/rm \"${2#*=}/package\"");
    system.add_system_program("sudo", sudo);
    system
}

#[test]
fn a_command_as_the_administrator_runs_through_sudo_without_a_question() {
    let system = prepare(AGREEING_SUDO);
    let target = system.offer_only(OwnerCommand::AptClean);
    let freed = run(&system.tools(), &target).unwrap();
    assert!(matches!(freed, Size::Exact(30_000..)), "{freed:?}");
    let program = system.in_root("usr/bin/apt-get");
    let archives = system.in_root("var/cache/apt/archives");
    let expected = format!(
        "-H -n -- {} -o Dir::Cache::Archives={} clean\n",
        program.display(),
        archives.display()
    );
    assert_eq!(system.read("sudo.log"), format!("-n -v\n{expected}"));
    assert_eq!(read_words(&target)[..2], ["sudo", "-H"]);
    assert!(target.needs_a_password());
}

#[test]
fn sudo_gets_no_variable_of_the_account() {
    let system = prepare("exit 1");
    let root = system.root.display();
    let script = format!("cd '{root}'\n/usr/bin/env > \"variables$1$2\"\n{AGREEING_SUDO}");
    system.add_system_program("sudo", &script);
    let target = system.offer_only(OwnerCommand::AptClean);
    let mut tools = system.tools();
    tools.ask_for_administrator_rights(&|| false).unwrap();
    run(&tools, &target).unwrap();
    for (file, is_the_question) in [
        ("variables-v", true),
        ("variables-n-v", false),
        ("variables-H-n", false),
    ] {
        let variables = system.read(file);
        assert!(
            variables.contains("LC_ALL=C.UTF-8\n"),
            "{file}: {variables}"
        );
        for line in variables.lines() {
            let name = line.split('=').next().unwrap();
            let is_from_the_shell = ["PWD", "OLDPWD", "SHLVL", "_"].contains(&name);
            let is_expected = ["PATH", "LC_ALL"].contains(&name) || is_from_the_shell;
            let is_terminal = is_the_question && name == "TERM";
            assert!(is_expected || is_terminal, "{file}: {line}");
        }
    }
}

#[test]
fn the_administrator_runs_the_command_without_sudo() {
    let system = prepare(REFUSING_SUDO);
    let mut tools = system.tools();
    tools.is_administrator = true;
    let mut offers = system.offer_with(&tools, OwnerCommand::AptClean).unwrap();
    let target = offers.remove(0);
    assert!(!target.needs_a_password());
    tools.ask_for_administrator_rights(&|| false).unwrap();
    run(&tools, &target).unwrap();
    assert!(system.root.join("started").exists());
    assert_eq!(system.read("sudo.log"), "");
}

#[test]
fn without_a_terminal_a_refused_sudo_skips_the_item_and_prints_the_command() {
    let system = prepare(REFUSING_SUDO);
    let target = system.offer_only(OwnerCommand::AptClean);
    let error = run(&system.tools(), &target).unwrap_err();
    assert!(matches!(error, OwnerError::NoRights { .. }), "{error}");
    let by_hand = format!(
        "the right to run it could not be tested: sudo: a password is required. To do it yourself, run: sudo -H {} -o Dir::Cache::Archives={} clean",
        system.in_root("usr/bin/apt-get").display(),
        system.in_root("var/cache/apt/archives").display()
    );
    assert_eq!(error.to_string(), by_hand);
    assert!(!system.root.join("started").exists());
}

#[test]
fn a_refused_password_starts_nothing_afterwards() {
    let system = prepare(
        "[ \"$1\" = -v ] && exit 1; printf '%s\\n' \"$*\" >> sudo.log; shift 3; exec \"$@\"",
    );
    let target = system.offer_only(OwnerCommand::AptClean);
    let mut tools = system.tools();
    let refused = tools.ask_for_administrator_rights(&|| false);
    assert!(matches!(refused, Err(RightsError::Refused)));
    let error = run(&tools, &target).unwrap_err();
    assert!(matches!(error, OwnerError::NoRights { .. }), "{error}");
    assert_eq!(system.read("sudo.log"), "");
    assert!(!system.root.join("started").exists());
}

#[test]
fn a_question_of_sudo_can_be_left() {
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    let system = prepare("exec /bin/sleep 30");
    let started = Instant::now();
    let looks = Cell::new(0);
    let must_stop = || {
        looks.set(looks.get() + 1);
        looks.get() > 3
    };
    let mut tools = system.tools();
    let asked = tools.ask_for_administrator_rights(&must_stop);
    assert!(matches!(asked, Err(RightsError::Interrupted)));
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn a_sudo_that_others_may_change_is_not_used() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    let system = prepare(AGREEING_SUDO);
    let sudo = system.in_root("usr/bin/sudo");
    fs::set_permissions(&sudo, Permissions::from_mode(0o777)).unwrap();
    let asked = system.tools().ask_for_administrator_rights(&|| false);
    assert!(matches!(asked, Err(RightsError::NoSudo)));
    assert_eq!(system.read("sudo.log"), "");
}

#[test]
fn a_value_in_another_form_never_reaches_a_command() {
    let system = MadeUpSystem::new();
    system.add_system_program("sudo", AGREEING_SUDO);
    let snap = system.add_system_program("snap", "true > started");
    let place = system.in_root("var/lib/snapd/snaps");
    system.fill(&place, 10);
    let run_with = |name: &str, revision: &str| {
        let words = [
            "sudo",
            "-H",
            snap.to_str().unwrap(),
            "remove",
            &format!("--revision={revision}"),
            name,
        ];
        let target = Target::Owner {
            command: OwnerCommand::SnapOldRevisions,
            command_line: words.map(str::to_string).to_vec(),
            passed_on: Vec::new(),
            extra: vec![name.into(), revision.into()],
            place: Some(place.clone()),
            also_changes: Vec::new(),
            shown: None,
        };
        run(&system.tools(), &target)
    };
    for (name, revision) in [
        ("--purge", "1"),
        ("a b", "1"),
        ("vlc", "1 --purge"),
        ("vlc", ""),
    ] {
        let error = run_with(name, revision).unwrap_err();
        assert!(matches!(error, OwnerError::WrongTarget(_)), "{error}");
        assert!(!system.root.join("started").exists());
    }
    run_with("vlc", "200").unwrap();
    assert!(system.root.join("started").exists());
}

#[test]
fn a_command_that_ran_and_failed_is_never_said_to_have_been_left_out() {
    let system = prepare(AGREEING_SUDO);
    system.add_system_program(
        "apt-get",
        "true > started; echo 'sudo: unable to resolve host here' >&2; exit 1",
    );
    let target = system.offer_only(OwnerCommand::AptClean);
    let error = run(&system.tools(), &target).unwrap_err();
    assert!(system.root.join("started").exists());
    assert!(matches!(error, OwnerError::Failed { .. }), "{error}");
}

#[test]
fn a_root_login_starts_only_what_root_alone_can_change() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    let system = MadeUpSystem::of_the_administrator();
    system.fill(&system.in_home(".cache/uv"), 10);
    let program = system.add_user_program("uv", "true > started");
    let mut tools = system.tools();
    tools.is_administrator = true;
    let mut offers = system
        .offer_with(&tools, OwnerCommand::UvCacheClean)
        .unwrap();
    let target = offers.remove(0);
    for changeable in [program.as_path(), program.parent().unwrap()] {
        fs::set_permissions(changeable, Permissions::from_mode(0o777)).unwrap();
        run(&tools, &target).unwrap_err();
        assert!(!system.root.join("started").exists(), "{changeable:?}");
        fs::set_permissions(changeable, Permissions::from_mode(0o755)).unwrap();
    }
    run(&tools, &target).unwrap();
}

#[test]
fn a_root_login_gives_a_program_only_the_folders_that_root_alone_can_change() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    let system = MadeUpSystem::of_the_administrator();
    system.fill(&system.in_home(".cache/uv"), 10);
    system.add_script("user-bin", "uv", "#!/usr/bin/env made-up-interpreter\n");
    let mut tools = system.tools();
    let folders = ["open/bin", "local/bin", "user-bin", "missing"];
    let folders = folders.map(|folder| system.in_root(folder));
    tools.search_path = std::env::join_paths(folders).unwrap();
    tools.is_administrator = true;
    for name in ["open", "local"] {
        make_folder(&system.in_root(name));
        let script = format!("true > {name}-ran");
        system.add_program(&format!("{name}/bin"), "made-up-interpreter", &script);
    }
    let mut offers = system
        .offer_with(&tools, OwnerCommand::UvCacheClean)
        .unwrap();
    let target = offers.remove(0);
    for changeable in ["open/bin", "open"].map(|folder| system.in_root(folder)) {
        fs::set_permissions(&changeable, Permissions::from_mode(0o777)).unwrap();
        run(&tools, &target).unwrap();
        assert!(system.root.join("local-ran").exists());
        assert!(!system.root.join("open-ran").exists());
        fs::set_permissions(&changeable, Permissions::from_mode(0o755)).unwrap();
        fs::remove_file(system.root.join("local-ran")).unwrap();
    }
    run(&tools, &target).unwrap();
    assert!(system.root.join("open-ran").exists());
}

#[test]
fn a_command_as_the_administrator_gets_only_folders_of_the_system() {
    let system = MadeUpSystem::new();
    let mut tools = system.tools();
    let rows = crate::exec::owner::table::TABLE.iter();
    for row in rows.filter(|row| row.needs_administrator) {
        for is_administrator in [false, true] {
            tools.is_administrator = is_administrator;
            let search_path = tools.choose_search_path(row);
            for folder in std::env::split_paths(&search_path) {
                let name = folder.strip_prefix(&system.root).unwrap();
                let name = name.to_str().unwrap();
                assert!(["usr/bin", "usr/sbin", "bin", "sbin"].contains(&name));
            }
        }
    }
}

#[test]
fn no_command_of_windows_names_sudo() {
    use crate::exec::owner::table::find_row;
    use crate::safety::System;

    let mut tools = MadeUpSystem::new().tools();
    for is_administrator in [false, true] {
        tools.is_administrator = is_administrator;
        let row = find_row(OwnerCommand::ComponentStore, System::Windows).unwrap();
        assert!(!tools.uses_sudo_for(row));
        let row = find_row(OwnerCommand::AptClean, System::Linux).unwrap();
        assert_eq!(tools.uses_sudo_for(row), !is_administrator);
    }
}
