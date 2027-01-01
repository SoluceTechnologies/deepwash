use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{RevealError, SYSTEM_FOLDERS, find_opener, has_a_display, prepare};
use crate::safety::System;

const EVERY_SYSTEM: [System; 3] = [System::Linux, System::MacOs, System::Windows];

fn look_up(variables: &[(&str, &str)], name: &str) -> Option<OsString> {
    let mut variables = variables.iter();
    let found = variables.find(|(known, _)| *known == name);
    found.map(|(_, value)| value.into())
}

fn has_a_display_with(system: System, variables: &[(&str, &str)]) -> bool {
    has_a_display(system, &|name| look_up(variables, name))
}

fn locate(path: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(format!("C:{path}"))
    } else {
        path.into()
    }
}

#[test]
fn nothing_is_offered_without_a_display() {
    assert!(!has_a_display_with(System::Linux, &[]));
    assert!(!has_a_display_with(System::Linux, &[("DISPLAY", "")]));
    assert!(has_a_display_with(System::Linux, &[("DISPLAY", ":0")]));
    let wayland = [("WAYLAND_DISPLAY", "wayland-0")];
    assert!(has_a_display_with(System::Linux, &wayland));
    for system in EVERY_SYSTEM {
        for mark in ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"] {
            let variables = [("DISPLAY", "localhost:10.0"), (mark, "192.0.2.1 22")];
            assert!(!has_a_display_with(system, &variables), "{mark}");
        }
    }
    assert!(has_a_display_with(System::MacOs, &[]));
    assert!(has_a_display_with(System::Windows, &[]));
}

#[test]
fn a_path_that_starts_with_a_dash_is_given_whole() {
    let path = locate("/videos/--help, now/-rf name");
    let whole = path.to_str().unwrap();
    let windows = prepare(System::Windows, &path, &|_| None).unwrap();
    let expected = format!("/select,\"{whole}\"");
    assert_eq!(windows.arguments, [OsString::from(expected)]);
    let apple = prepare(System::MacOs, &path, &|_| None).unwrap();
    assert_eq!(apple.arguments, [OsString::from("-R"), path.clone().into()]);
    if let Ok(linux) = prepare(System::Linux, &path, &|_| None) {
        assert_eq!(linux.arguments, [path.parent().unwrap()]);
    }
    for system in EVERY_SYSTEM {
        let refused = prepare(system, Path::new("-rf"), &|_| None);
        assert!(matches!(refused, Err(RevealError::UnusablePath)));
    }
}

#[test]
fn a_program_inside_the_analysed_folder_is_never_started() {
    let analysed = tempfile::TempDir::new().unwrap();
    let fake = analysed.path().join("xdg-open");
    std::fs::copy(std::env::current_exe().unwrap(), &fake).unwrap();
    let path = analysed.path().join("film.mkv");
    let variables = |name: &str| (name == "PATH").then(|| analysed.path().into());
    for system in EVERY_SYSTEM {
        let program = match prepare(system, &path, &variables) {
            Ok(start) => start.program,
            Err(RevealError::NotInstalled { .. }) => continue,
            Err(error) => panic!("{error}"),
        };
        assert!(!program.starts_with(analysed.path()), "{program:?}");
    }
    let found = find_opener(&[&analysed.path().join("missing"), analysed.path()]);
    assert_eq!(found.ok(), cfg!(any(unix, windows)).then_some(fake));
    assert!(SYSTEM_FOLDERS.iter().all(|folder| folder.starts_with('/')));
}

#[test]
fn only_a_full_path_of_the_system_folder_is_believed() {
    let path = locate("/videos/film.mkv");
    for folder in ["", "relative"] {
        let start = prepare(System::Windows, &path, &|_| Some(folder.into())).unwrap();
        assert_eq!(start.program, Path::new(r"C:\Windows").join("explorer.exe"));
    }
}

#[cfg(unix)]
mod on_unix {
    use std::fs;
    use std::io::ErrorKind;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use tempfile::TempDir;

    use super::super::{Start, launch};
    use super::{RevealError, SYSTEM_FOLDERS};

    fn write_program(folder: &Path, text: &str) -> PathBuf {
        let program = folder.join("made-up manager");
        fs::write(&program, format!("#!/bin/sh\n{text}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        program
    }

    fn launch_program(program: PathBuf) -> Result<Option<i32>, RevealError> {
        let arguments = vec!["/videos/$(touch here); -rf".into()];
        let start = Start { program, arguments };
        let started = Instant::now();
        loop {
            match launch(&start) {
                Err(RevealError::NotStarted { source })
                    if source.kind() == ErrorKind::ExecutableFileBusy
                        && started.elapsed() < Duration::from_secs(20) => {}
                outcome => return Ok(outcome?.map(|status| status.code().unwrap())),
            }
        }
    }

    #[test]
    fn the_program_gets_one_argument_without_a_shell_and_only_system_folders() {
        let folder = TempDir::new().unwrap();
        let told = r#"printf '%s|' "$#" "$1" "$PATH" "$BROWSER" "$(pwd -P)" > told"#;
        let program = write_program(folder.path(), told);
        assert_eq!(launch_program(program).unwrap(), Some(0));
        let told = fs::read_to_string(folder.path().join("told")).unwrap();
        let told: Vec<&str> = told.split('|').collect();
        assert_eq!(told[0], "1");
        assert_eq!(told[1], "/videos/$(touch here); -rf");
        assert_eq!(told[2], SYSTEM_FOLDERS.join(":"));
        assert_eq!(told[3], "");
        let real = fs::canonicalize(folder.path()).unwrap();
        assert_eq!(Path::new(told[4]), real);
        assert!(!folder.path().join("here").exists());
    }

    #[test]
    fn a_manager_that_stays_open_is_not_waited_for_and_a_refusal_is_told() {
        let folder = TempDir::new().unwrap();
        let program = write_program(folder.path(), "exec sleep 4");
        let started = Instant::now();
        assert_eq!(launch_program(program).unwrap(), None);
        assert!(started.elapsed() < Duration::from_millis(3_500));
        let program = write_program(folder.path(), "exit 3");
        assert_eq!(launch_program(program).unwrap(), Some(3));
        let missing = launch_program(folder.path().join("missing"));
        assert!(matches!(missing, Err(RevealError::NotInstalled { .. })));
    }
}
