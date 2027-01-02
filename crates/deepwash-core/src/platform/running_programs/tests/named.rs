use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::{DEEPWASH, START_OF_DEEPWASH, describe_program};
use crate::platform::RunningPrograms;
use crate::platform::running_programs::names::ProgramNames;
use crate::platform::running_programs::places::Places;
use crate::platform::running_programs::{ProgramMounts, RunningProgram};
use crate::platform::system::normalize_for_comparison;

pub struct MadeUpProgram {
    pub name: String,
    pub file: Option<PathBuf>,
    pub working_folder: Option<PathBuf>,
}

impl MadeUpProgram {
    pub fn named(name: &str) -> Self {
        Self {
            name: name.into(),
            file: None,
            working_folder: None,
        }
    }

    fn describe(&self, id: u32) -> RunningProgram {
        let locate = |place: &Option<PathBuf>| Places {
            normalized: place
                .iter()
                .map(|place| normalize_for_comparison(place))
                .collect(),
            on_device: None,
        };
        RunningProgram {
            names: self.read_names(),
            working_folder: locate(&self.working_folder),
            file: locate(&self.file),
            ..describe_program(id, 1, START_OF_DEEPWASH)
        }
    }

    fn read_names(&self) -> ProgramNames {
        ProgramNames::read(OsStr::new(&self.name), self.file.as_deref())
    }
}

impl RunningPrograms {
    pub fn make_up(others: &[MadeUpProgram], waiting: &[MadeUpProgram]) -> Self {
        let others = others.iter().enumerate();
        Self {
            own_id: DEEPWASH,
            own_start_time: START_OF_DEEPWASH,
            programs: others
                .map(|(index, program)| program.describe(1_000 + index as u32))
                .collect(),
            programs_that_wait_for_us: waiting.iter().map(|program| program.describe(1)).collect(),
            mounts: ProgramMounts::read(),
        }
    }
}

fn find(running: &MadeUpProgram, wanted: &[&str]) -> Option<String> {
    let wanted: Vec<String> = wanted.iter().map(|name| name.to_string()).collect();
    let programs = RunningPrograms::make_up(std::slice::from_ref(running), &[]);
    programs.find_named(&wanted).map(str::to_string)
}

#[test]
fn the_terminal_that_runs_deepwash_counts_as_running() {
    let terminal = MadeUpProgram {
        file: Some("/usr/bin/ghostty".into()),
        ..MadeUpProgram::named("ghostty")
    };
    let programs = RunningPrograms::make_up(&[], &[terminal]);
    let wanted = ["kitty".to_string(), "ghostty".to_string()];
    assert_eq!(programs.find_named(&wanted), Some("ghostty"));
    assert_eq!(programs.find_named(&wanted[..1]), None);
    assert_eq!(programs.find_inside(Path::new("/usr/bin")), None);
}

#[test]
fn a_name_cut_at_15_letters_is_found() {
    let cut = MadeUpProgram::named("telegram-deskto");
    assert!(find(&cut, &["telegram-desktop"]).is_some());
    assert!(find(&cut, &["Telegram-Desktop"]).is_some());
    assert!(find(&cut, &["telegram-dashboard"]).is_none());
    for shorter in ["telegram-deskt", "telegram"] {
        let shorter = MadeUpProgram::named(shorter);
        assert!(find(&shorter, &["telegram-desktop"]).is_none());
    }
    let whole = MadeUpProgram::named("telegram-desktop-helper");
    assert!(find(&whole, &["telegram-desktop"]).is_none());
}

#[test]
fn names_are_compared_without_letter_case_and_exe() {
    for running in ["Slack", "slack", "SLACK.EXE", "slack.exe"] {
        let program = MadeUpProgram::named(running);
        for wanted in ["slack", "Slack", "Slack.exe"] {
            assert_eq!(find(&program, &[wanted]).as_deref(), Some(running));
        }
    }
    for other in ["slack-helper", "slac", "exe", ".exe", "sl\u{e9}ck", ""] {
        assert_eq!(find(&MadeUpProgram::named(other), &["slack"]), None);
    }
}

#[test]
fn a_program_is_found_by_the_name_of_its_file_too() {
    for file in ["slack", "Slack", "slack (deleted)"] {
        let program = MadeUpProgram {
            file: Some(Path::new("/opt/slack").join(file)),
            ..MadeUpProgram::named("MainThread")
        };
        let found = find(&program, &["slack"]).unwrap();
        assert!(found.eq_ignore_ascii_case("slack"), "{found}");
        assert_eq!(find(&program, &["opt"]), None);
    }
}

#[test]
fn a_program_of_the_computer_is_found_by_its_name() {
    let own_file = std::env::current_exe().unwrap();
    let own_name = own_file.file_name().unwrap().to_str().unwrap().to_string();
    let programs = RunningPrograms::read().unwrap();
    assert!(programs.find_named(&[own_name]).is_some());
    assert_eq!(programs.find_named(&["no-such-program-runs".into()]), None);
}

#[test]
fn a_name_that_linux_cut_is_shown_whole() {
    for (name, file, shown) in [
        (
            "made-up-server-",
            "/usr/sbin/made-up-server-of-acme",
            "made-up-server-of-acme",
        ),
        ("made-up-server-", "/usr/bin/python3", "made-up-server-"),
        ("made-up", "/usr/bin/made-up-long", "made-up"),
    ] {
        let program = MadeUpProgram {
            file: Some(file.into()),
            ..MadeUpProgram::named(name)
        };
        assert_eq!(program.read_names().shown(), shown);
    }
}
