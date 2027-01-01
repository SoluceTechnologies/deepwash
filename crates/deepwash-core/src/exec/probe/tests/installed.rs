use std::ffi::OsStr;
use std::process::Command;

use super::fixtures::LONG_ENOUGH;
use crate::exec::probe::installed::{
    CASKS, DEBIAN_OWNERS, DEBIAN_PACKAGES, DEBIAN_PACKAGES_CHOSEN_BY_HAND, FLATPAKS, LAST_USE,
    PACMAN_OWNERS, PACMAN_PACKAGES, Question, RPM_OWNERS, RPM_PACKAGES, SNAPS,
    isolate_package_program,
};
use crate::exec::probe::{ProbeError, Program, ask, probe};
use crate::model::CancelToken;

const QUESTIONS: [&Question; 11] = [
    &CASKS,
    &DEBIAN_OWNERS,
    &DEBIAN_PACKAGES,
    &DEBIAN_PACKAGES_CHOSEN_BY_HAND,
    &FLATPAKS,
    &LAST_USE,
    &PACMAN_OWNERS,
    &PACMAN_PACKAGES,
    &RPM_OWNERS,
    &RPM_PACKAGES,
    &SNAPS,
];

const WORDS_THAT_CHANGE_SOMETHING: [&str; 12] = [
    "install",
    "remove",
    "purge",
    "erase",
    "upgrade",
    "update",
    "refresh",
    "sync",
    "manual",
    "auto",
    "hold",
    "uninstall",
];

#[test]
fn no_question_about_installed_programs_changes_something() {
    for question in QUESTIONS {
        for argument in question.write_arguments(&[]) {
            let words = argument.to_str().unwrap();
            let words = words.trim_start_matches('-');
            assert!(
                !WORDS_THAT_CHANGE_SOMETHING.contains(&words),
                "{question:?}"
            );
            assert!(
                !argument.to_str().unwrap().starts_with("-S"),
                "{question:?}"
            );
        }
    }
}

#[test]
fn a_package_program_answers_only_the_questions_of_the_list() {
    for program in [
        Program::DpkgQuery,
        Program::AptMark,
        Program::Rpm,
        Program::Pacman,
        Program::Snap,
        Program::Flatpak,
        Program::Brew,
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
        let refusal = ask(question, &files, LONG_ENOUGH, &CancelToken::new());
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
    isolate_package_program(&mut command, Program::Brew);
    let variables: Vec<&OsStr> = command.get_envs().map(|(name, _)| name).collect();
    for name in ["DPKG_ADMINDIR", "LANGUAGE", "APT_CONFIG", "RPM_CONFIGDIR"] {
        assert!(!variables.contains(&OsStr::new(name)), "{name}");
    }
    for name in ["LC_ALL", "HOMEBREW_NO_AUTO_UPDATE"] {
        assert!(variables.contains(&OsStr::new(name)), "{name}");
    }
}
