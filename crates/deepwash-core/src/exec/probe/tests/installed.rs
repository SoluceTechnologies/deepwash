use std::ffi::OsStr;
use std::process::Command;
use std::time::Duration;

use super::fixtures::LONG_ENOUGH;
use crate::exec::probe::installed::{
    DEBIAN_OWNERS, LAST_USE, PACMAN_OWNERS, PACMAN_PACKAGES, RPM_OWNERS, SNAPS,
    isolate_package_program,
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
