use super::fixtures::{AGREEING_SUDO, MadeUpSystem, REFUSING_SUDO, read_words};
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
        "-n -- {} -o Dir::Cache::Archives={} clean\n",
        program.display(),
        archives.display()
    );
    assert_eq!(system.read("sudo.log"), expected);
    assert_eq!(read_words(&target)[0], "sudo");
    assert!(target.needs_a_password());
}

#[test]
fn the_administrator_runs_the_command_without_sudo() {
    let system = prepare(REFUSING_SUDO);
    let mut tools = system.tools();
    tools.is_administrator = true;
    let mut offers = system.offer_with(&tools, OwnerCommand::AptClean).unwrap();
    let target = offers.remove(0);
    assert!(!target.needs_a_password());
    tools.ask_for_administrator_rights().unwrap();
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
        "sudo: a password is required. To do it yourself, run: sudo {} -o Dir::Cache::Archives={} clean",
        system.in_root("usr/bin/apt-get").display(),
        system.in_root("var/cache/apt/archives").display()
    );
    assert_eq!(error.to_string(), by_hand);
    assert!(!system.root.join("started").exists());
}

#[test]
fn a_refused_password_starts_nothing_afterwards() {
    let system = prepare(
        "[ \"$1\" = -v ] && exit 1; printf '%s\\n' \"$*\" >> sudo.log; shift 2; exec \"$@\"",
    );
    let target = system.offer_only(OwnerCommand::AptClean);
    let mut tools = system.tools();
    let refused = tools.ask_for_administrator_rights();
    assert!(matches!(refused, Err(RightsError::Refused)));
    let error = run(&tools, &target).unwrap_err();
    assert!(matches!(error, OwnerError::NoRights { .. }), "{error}");
    assert_eq!(system.read("sudo.log"), "");
    assert!(!system.root.join("started").exists());
}

#[test]
fn a_program_that_fails_as_sudo_would_but_wrote_something_is_no_refusal() {
    let system = prepare("echo working; echo 'sudo: but failed' >&2; exit 1");
    let target = system.offer_only(OwnerCommand::AptClean);
    let error = run(&system.tools(), &target).unwrap_err();
    assert!(matches!(error, OwnerError::Failed { .. }), "{error}");
}

#[test]
fn a_sudo_that_others_may_change_is_not_used() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    let system = prepare(AGREEING_SUDO);
    let sudo = system.in_root("usr/bin/sudo");
    fs::set_permissions(&sudo, Permissions::from_mode(0o777)).unwrap();
    let asked = system.tools().ask_for_administrator_rights();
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
            snap.to_str().unwrap(),
            "remove",
            &format!("--revision={revision}"),
            name,
        ];
        let target = Target::Owner {
            command: OwnerCommand::SnapOldRevisions,
            command_line: words.map(str::to_string).to_vec(),
            extra: vec![name.into(), revision.into()],
            place: place.clone(),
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
