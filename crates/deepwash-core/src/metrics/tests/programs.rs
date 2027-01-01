use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

use crate::metrics::programs::{Program, ProgramReader, explain_hidden_programs, name_application};
use crate::metrics::{Part, Percent, ProgramUse};

const SECOND: Option<Duration> = Some(Duration::from_secs(1));
const CORES: usize = 4;

fn program(id: u32, application: &str, processor_time: u64, memory: u64) -> Program {
    Program {
        identity: (id, 1_000),
        application: application.into(),
        processor_milliseconds: processor_time,
        memory,
    }
}

fn describe(program: &ProgramUse) -> (&str, u32, Option<f64>, u64) {
    let processor = program.processor.map(Percent::value);
    (&program.name, program.count, processor, program.memory)
}

#[test]
fn programs_of_one_application_are_added_up() {
    let mut reader = ProgramReader::default();
    let first = vec![
        program(1, "editor", 1_000, 10),
        program(2, "editor", 0, 20),
        program(3, "shell", 50, 900),
    ];
    let first = reader.add_up(first, CORES, None);
    let shown: Vec<_> = first.iter().map(describe).collect();
    assert_eq!(shown, [("shell", 1, None, 900), ("editor", 2, None, 30)]);

    let second = vec![
        program(1, "editor", 1_400, 10),
        program(2, "editor", 400, 20),
        program(3, "shell", 50, 900),
    ];
    let second = reader.add_up(second, CORES, SECOND);
    let shown: Vec<_> = second.iter().map(describe).collect();
    let expected = [("editor", 2, Some(20.0), 30), ("shell", 1, Some(0.0), 900)];
    assert_eq!(shown, expected);
}

#[test]
fn a_program_that_started_since_the_last_sample_counts_from_its_start() {
    let mut reader = ProgramReader::default();
    reader.add_up(vec![program(1, "shell", 50, 1)], CORES, None);
    let second = vec![program(1, "shell", 50, 1), program(2, "compiler", 1_000, 1)];
    let second = reader.add_up(second, CORES, SECOND);
    assert_eq!(describe(&second[0]), ("compiler", 1, Some(25.0), 1));
}

#[test]
fn another_program_with_the_same_number_does_not_continue_the_first() {
    let mut reader = ProgramReader::default();
    reader.add_up(vec![program(7, "shell", 90_000, 1)], CORES, None);
    let mut other = program(7, "shell", 400, 1);
    other.identity = (7, 2_000);
    let second = reader.add_up(vec![other], CORES, SECOND);
    assert_eq!(describe(&second[0]), ("shell", 1, Some(10.0), 1));
}

#[test]
fn a_program_that_tells_nothing_is_left_out() {
    let programs = vec![program(1, "hidden", 0, 0), program(2, "shell", 0, 5)];
    let shown = ProgramReader::default().add_up(programs, CORES, None);
    let names: Vec<_> = shown.iter().map(|program| &program.name).collect();
    assert_eq!(names, ["shell"]);
}

#[test]
fn programs_of_other_accounts_are_counted_where_they_can_hide() {
    let programs = [
        program(0, "system", 0, 0),
        program(1, "hidden", 0, 0),
        program(2, "hidden too", 0, 0),
        program(3, "shell", 0, 5),
    ];
    let missing = explain_hidden_programs(&programs, true).unwrap();
    assert_eq!(missing.what, Part::Programs);
    assert!(missing.why.ends_with(": 2"), "{}", missing.why);
    assert_eq!(explain_hidden_programs(&programs, false), None);
    assert_eq!(explain_hidden_programs(&programs[3..], true), None);
}

#[test]
fn no_application_uses_more_than_the_whole_processor() {
    let mut reader = ProgramReader::default();
    reader.add_up(vec![program(1, "editor", 0, 1)], 1, None);
    let second = reader.add_up(vec![program(1, "editor", 1_020, 1)], 1, SECOND);
    assert_eq!(describe(&second[0]).2, Some(100.0));
}

#[test]
fn an_application_is_named_after_its_bundle_or_its_file() {
    let name = |file: &str, program: &str| {
        let file = Some(Path::new(file)).filter(|file| !file.as_os_str().is_empty());
        name_application(file, OsStr::new(program))
    };
    let helper = "/Applications/Editor.app/Contents/Frameworks/Editor Helper.app/MacOS/Helper";
    assert_eq!(name(helper, "Helper"), "Editor");
    assert_eq!(name("/usr/lib/browser/browser", "Web Content"), "browser");
    assert_eq!(name("/programs/editor.EXE", "editor.EXE"), "editor");
    assert_eq!(name("", "service.exe"), "service");
    assert_eq!(
        name("/opt/assistant/versions/2.1.3", "assistant"),
        "assistant"
    );
    assert_eq!(name("/usr/bin/python3.12", "script"), "python3.12");
}

#[test]
fn names_of_programs_are_cleaned() {
    let name = name_application(
        Some(Path::new("/opt/red\u{1b}[31m\u{202e}name")),
        OsStr::new("red"),
    );
    assert_eq!(name, "red\u{fffd}[31m\u{fffd}name");
    let name = name_application(None, OsStr::new("line\nbreak"));
    assert_eq!(name, "line\u{fffd}break");
}
