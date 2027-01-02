use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::fixtures::LONG_ENOUGH;
use crate::exec::probe::installed::{
    DEBIAN_FILES, DEBIAN_OWNERS, LAST_USE, PACMAN_FILES, PACMAN_OWNERS, PACMAN_PACKAGES,
    PATH_OF_ROOT, RPM_FILES, RPM_OWNERS, SNAPS, isolate_package_program, list_variables,
};
use crate::exec::probe::{ProbeError, Program, ask, probe};
use crate::model::CancelToken;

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
        Program::Dnf,
        Program::Zypper,
    ] {
        for arguments in [["list"].as_slice(), &["showmanual"], &[]] {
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
    isolate_package_program(&mut command);
    let variables: Vec<&OsStr> = command.get_envs().map(|(name, _)| name).collect();
    for name in ["DPKG_ADMINDIR", "LANGUAGE", "APT_CONFIG", "RPM_CONFIGDIR"] {
        assert!(!variables.contains(&OsStr::new(name)), "{name}");
    }
    assert!(variables.contains(&OsStr::new("LC_ALL")));
}

#[test]
fn root_gets_its_own_home_and_nothing_else_of_the_account() {
    let of_the_account = |name: &str| Some(format!("/home/zoe/{name}").into());
    let home = PathBuf::from("/root");
    let given = list_variables(&of_the_account, Some(Some(home)));
    let given: Vec<(&str, &str)> = given
        .iter()
        .map(|(name, value)| (*name, value.to_str().unwrap()))
        .collect();
    let expected = [
        ("LC_ALL", "C.UTF-8"),
        ("PATH", PATH_OF_ROOT),
        ("USER", "root"),
        ("LOGNAME", "root"),
        ("HOME", "/root"),
    ];
    assert_eq!(given, expected);
    let without_an_entry = list_variables(&of_the_account, Some(None));
    assert!(without_an_entry.iter().all(|(name, _)| *name != "HOME"));
    let own = list_variables(&of_the_account, None);
    for name in ["HOME", "TMPDIR", "USER", "PATH"] {
        let value = own.iter().find(|(given, _)| *given == name);
        assert_eq!(value.unwrap().1, *format!("/home/zoe/{name}"));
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
