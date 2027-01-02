use std::ffi::OsStr;
use std::process::Command;
use std::time::Duration;

use super::fixtures::LONG_ENOUGH;
use crate::exec::owner::SystemPrograms;
use crate::exec::probe::installed::{
    DEBIAN_FILES, DEBIAN_OWNERS, LAST_USE, PACMAN_FILES, PACMAN_OWNERS, PACMAN_PACKAGES, RPM_FILES,
    RPM_OWNERS, SNAPS, choose_environment, isolate_package_program,
};
use crate::exec::probe::{
    DAMAGED_PROPERTY_LISTS, FAILED_SERVICES, FAILED_SERVICES_OF_THE_USER, LAST_OPTIMIZATIONS,
    ProbeError, Program, TRIM_TIMER, UNNEEDED_DEBIAN_PACKAGES,
    UNNEEDED_DEBIAN_PACKAGES_FOR_AN_ADMINISTRATOR, UNNEEDED_PACMAN_PACKAGES, ask, probe,
};
use crate::model::CancelToken;
use crate::platform::AccountEntry;

#[test]
fn a_package_program_answers_only_the_questions_of_the_list() {
    for program in [
        Program::DpkgQuery,
        Program::AptMark,
        Program::Rpm,
        Program::Pacman,
        Program::Snap,
        Program::Mdls,
        Program::AptGet,
        Program::Systemctl,
        Program::Plutil,
        Program::Wevtutil,
        Program::Dnf,
        Program::Zypper,
    ] {
        for arguments in [["list"].as_slice(), &["autoremove"], &["restart"], &[]] {
            let arguments: Vec<&OsStr> = arguments.iter().map(OsStr::new).collect();
            let refusal = probe(program, &arguments, None, LONG_ENOUGH, &CancelToken::new());
            assert!(
                matches!(refusal, Err(ProbeError::NotReadOnly { .. })),
                "{program} {arguments:?}"
            );
        }
    }
}

#[test]
fn only_plain_full_paths_are_asked_about() {
    for (question, files) in [
        (&DEBIAN_OWNERS, ["--admindir=/tmp"].as_slice()),
        (&DEBIAN_OWNERS, &["/usr/a.desktop", "b.desktop"]),
        (&RPM_OWNERS, &["/usr/a\n/b"]),
        (&PACMAN_OWNERS, &[]),
        (&LAST_USE, &["-plist"]),
        (&LAST_USE, &["/Applications/A.app", "/Applications/B.app"]),
        (&SNAPS, &["/snap/a"]),
    ] {
        let files: Vec<&OsStr> = files.iter().map(OsStr::new).collect();
        let refusal = ask(question, &files, &CancelToken::new());
        assert!(
            matches!(refusal, Err(ProbeError::NotReadOnly { .. })),
            "{question:?} {files:?}"
        );
    }
}

#[test]
fn files_stand_after_the_end_of_the_options() {
    let file = OsStr::new("/usr/share/applications/a.desktop");
    for question in [&DEBIAN_OWNERS, &RPM_OWNERS, &PACMAN_OWNERS] {
        let arguments = question.write_arguments(&[file]);
        assert!(
            arguments.ends_with(&[OsStr::new("--"), file]),
            "{question:?}"
        );
    }
}

#[test]
fn a_package_program_gets_no_variable_that_leads_it_elsewhere() {
    let mut command = Command::new("program");
    command.env("DPKG_ADMINDIR", "/made/up");
    isolate_package_program(Program::DpkgQuery, &mut command).unwrap();
    let variables: Vec<&OsStr> = command.get_envs().map(|(name, _)| name).collect();
    for name in ["DPKG_ADMINDIR", "LANGUAGE", "APT_CONFIG", "RPM_CONFIGDIR"] {
        assert!(!variables.contains(&OsStr::new(name)), "{name}");
    }
    assert!(variables.contains(&OsStr::new("LC_ALL")));
}

#[test]
fn root_gets_its_own_home_and_nothing_else_of_the_account() {
    let of_the_account = |name: &str| Some(format!("/home/zoe/{name}").into());
    let list_what_is_given = |entry_of_root: Option<&Option<AccountEntry>>| {
        let mut command = Command::new("program");
        let environment = choose_environment(&of_the_account, entry_of_root)?;
        environment.replace_that_of(&mut command);
        let read = |text: &OsStr| text.to_str().unwrap().to_string();
        let given = command.get_envs();
        let given = given.map(|(name, value)| (read(name), read(value.unwrap())));
        Some(given.collect::<Vec<_>>())
    };
    let entry = AccountEntry {
        name: "toor".into(),
        home: "/root".into(),
    };
    let search_path = SystemPrograms::of_this_computer().write_search_path();
    let expected = [
        ("HOME", "/root"),
        ("LC_ALL", "C.UTF-8"),
        ("LOGNAME", "toor"),
        ("PATH", search_path.to_str().unwrap()),
        ("USER", "toor"),
    ];
    let expected = expected.map(|(name, value)| (name.to_string(), value.to_string()));
    assert_eq!(list_what_is_given(Some(&Some(entry))).unwrap(), expected);
    assert_eq!(list_what_is_given(Some(&None)), None);
    let own = list_what_is_given(None).unwrap();
    for name in ["HOME", "TMPDIR", "USER", "PATH"] {
        let value = own.iter().find(|(given, _)| given == name);
        assert_eq!(value.unwrap().1, format!("/home/zoe/{name}"));
    }
}

#[test]
fn a_silent_answer_about_one_bundle_never_holds_the_list_for_long() {
    assert!(LAST_USE.longest_wait <= Duration::from_secs(5));
}

#[test]
fn files_without_an_owner_do_not_spoil_the_answer_about_the_others() {
    for (question, code, is_an_answer) in [
        (&PACMAN_OWNERS, 1, true),
        (&PACMAN_OWNERS, 12, true),
        (&RPM_OWNERS, 12, true),
        (&DEBIAN_OWNERS, 1, true),
        (&DEBIAN_OWNERS, 2, false),
        (&PACMAN_PACKAGES, 1, false),
        (&SNAPS, 1, false),
    ] {
        assert_eq!(question.accepts(code), is_an_answer, "{question:?} {code}");
    }
}

#[test]
fn the_questions_about_upkeep_are_exactly_these() {
    let units = "--type=automount,mount,path,service,socket,swap,timer";
    let list = ["list-units", "--state=failed", units, "--plain"];
    let quiet = ["--no-legend", "--no-pager", "--no-ask-password"];
    let simulation = [
        "--option=Dir::Log::Planner=/dev/null",
        "--option=Dir::Log::Solver=/dev/null",
        "--option=Debug::NoLocking=true",
        "--simulate",
        "autoremove",
    ];
    let without_caches = [
        "--option=Dir::Cache::pkgcache=",
        "--option=Dir::Cache::srcpkgcache=",
    ];
    let timer = ["show", "fstrim.timer", "--property=ActiveState"];
    let events = [
        "query-events",
        "Application",
        "/q:*[System[Provider[@Name='Microsoft-Windows-Defrag'] and (EventID=258)]]",
        "/c:20",
        "/rd:true",
        "/f:xml",
    ];
    for (question, expected) in [
        (&FAILED_SERVICES, [&list[..], &quiet].concat()),
        (
            &FAILED_SERVICES_OF_THE_USER,
            [&["--user"], &list[..], &quiet].concat(),
        ),
        (&TRIM_TIMER, [&timer[..], &quiet[1..]].concat()),
        (&UNNEEDED_DEBIAN_PACKAGES, simulation.to_vec()),
        (
            &UNNEEDED_DEBIAN_PACKAGES_FOR_AN_ADMINISTRATOR,
            [&without_caches[..], &simulation].concat(),
        ),
        (&UNNEEDED_PACMAN_PACKAGES, vec!["--query", "--info"]),
        (&LAST_OPTIMIZATIONS, events.to_vec()),
    ] {
        assert_eq!(question.write_arguments(&[]), expected);
        assert!(question.longest_wait <= Duration::from_secs(10));
        assert!(!question.accepts(1), "{question:?}");
    }
}

#[test]
fn plutil_only_looks_at_plain_files_and_may_find_a_damaged_one() {
    let file = OsStr::new("/Users/lena/Library/Preferences/a.plist");
    let arguments = DAMAGED_PROPERTY_LISTS.write_arguments(&[file]);
    assert_eq!(arguments, ["-lint", "--", file.to_str().unwrap()]);
    assert!(DAMAGED_PROPERTY_LISTS.accepts(1) && !DAMAGED_PROPERTY_LISTS.accepts(2));
    for file in ["-remove", "a.plist", "/a\n/b"] {
        let refusal = ask(
            &DAMAGED_PROPERTY_LISTS,
            &[OsStr::new(file)],
            &CancelToken::new(),
        );
        assert!(matches!(refusal, Err(ProbeError::NotReadOnly { .. })));
    }
}

#[test]
fn only_plain_names_of_packages_are_asked_about() {
    for question in [&DEBIAN_FILES, &RPM_FILES, &PACMAN_FILES] {
        for name in [
            "--admindir=/tmp",
            "",
            "-L",
            "a b",
            "dr*w",
            "/usr/bin/draw",
            "a\nb",
        ] {
            let refusal = ask(question, &[OsStr::new(name)], &CancelToken::new());
            assert!(
                matches!(refusal, Err(ProbeError::NotReadOnly { .. })),
                "{question:?} {name}"
            );
        }
        let refusal = ask(question, &[], &CancelToken::new());
        assert!(matches!(refusal, Err(ProbeError::NotReadOnly { .. })));
        let name = OsStr::new("lib-a++1.0:amd64");
        let arguments = question.write_arguments(&[name]);
        assert!(arguments.ends_with(&[OsStr::new("--"), name]));
    }
}
