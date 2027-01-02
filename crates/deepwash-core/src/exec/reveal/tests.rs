use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{
    RevealError, SYSTEM_FOLDERS, check_folder_around, find_program, find_windows_folder,
    has_a_display, list_arguments,
};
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
    let list = |system| list_arguments(system, &path).unwrap();
    let expected = format!("/select,\"{whole}\"");
    assert_eq!(list(System::Windows), [OsString::from(expected)]);
    let expected = [OsString::from("-R"), path.clone().into()];
    assert_eq!(list(System::MacOs), expected);
    assert_eq!(list(System::Linux), [path.parent().unwrap()]);
    for system in EVERY_SYSTEM {
        let refused = list_arguments(system, Path::new("-rf"));
        assert!(matches!(refused, Err(RevealError::UnusablePath)));
    }
}

#[test]
fn only_the_folders_of_the_system_are_searched_for_the_program() {
    let folder = tempfile::TempDir::new().unwrap();
    let place = folder.path().to_str().unwrap();
    let missing = format!("{place}/missing");
    for (system, name) in [
        (System::Linux, "xdg-open"),
        (System::Windows, "explorer.exe"),
    ] {
        let windows_folder = || Some(folder.path().to_path_buf());
        let find = || find_program(system, windows_folder(), &[&missing, place]);
        assert!(matches!(find(), Err(RevealError::NotInstalled { .. })));
        let program = folder.path().join(name);
        std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        assert_eq!(find().unwrap(), program);
    }
    let unknown = find_program(System::Windows, None, &[place]);
    assert!(matches!(unknown, Err(RevealError::NotInstalled { .. })));
}

#[test]
fn a_program_inside_the_analysed_folder_is_never_started() {
    assert!(SYSTEM_FOLDERS.iter().all(|folder| folder.starts_with('/')));
    let source = include_str!("../reveal.rs");
    for word in ["split_paths", "\"SystemRoot\"", "var_os(\"PATH\")"] {
        assert!(!source.contains(word), "{word}");
    }
    let found = find_program(System::CURRENT, find_windows_folder(), &SYSTEM_FOLDERS);
    if let Ok(program) = found {
        let is_of_the_system = ["/usr/bin", "/bin", "/run/current-system/sw/bin"]
            .iter()
            .any(|folder| program.starts_with(folder));
        assert!(is_of_the_system || cfg!(windows), "{program:?}");
    }
}

#[test]
fn only_a_real_folder_is_opened() {
    let sandbox = tempfile::TempDir::new().unwrap();
    let folder = sandbox.path().join("videos");
    let inside = folder.join("film.mkv");
    let refuses = || {
        let refused = check_folder_around(&inside);
        matches!(refused, Err(RevealError::NotAFolder { .. }))
    };
    assert!(refuses());
    std::fs::write(&folder, "[Desktop Entry]").unwrap();
    assert!(refuses());
    std::fs::remove_file(&folder).unwrap();
    std::fs::create_dir(&folder).unwrap();
    assert!(!refuses());
    #[cfg(unix)]
    {
        std::fs::rename(&folder, sandbox.path().join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(sandbox.path().join("elsewhere"), &folder).unwrap();
        assert!(refuses());
    }
}

#[cfg(windows)]
#[test]
fn the_system_tells_its_own_folder() {
    let folder = find_windows_folder().unwrap();
    assert!(folder.join("explorer.exe").is_file(), "{folder:?}");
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

    const LONG_ENOUGH: Duration = Duration::from_secs(60);

    fn write_program(folder: &Path, text: &str) -> PathBuf {
        let program = folder.join("made-up manager");
        fs::write(&program, format!("#!/bin/sh\n{text}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        program
    }

    fn launch_program(program: PathBuf, patience: Duration) -> Option<i32> {
        let arguments = vec!["/videos/$(touch here); -rf".into()];
        let start = Start { program, arguments };
        let started = Instant::now();
        loop {
            match launch(&start, patience) {
                Err(RevealError::NotStarted { source })
                    if source.kind() == ErrorKind::ExecutableFileBusy
                        && started.elapsed() < LONG_ENOUGH => {}
                outcome => return outcome.unwrap().map(|status| status.code().unwrap()),
            }
        }
    }

    #[test]
    fn the_program_gets_one_argument_without_a_shell_and_only_system_folders() {
        let folder = TempDir::new().unwrap();
        let told = r#"printf '%s|' "$#" "$1" "$PATH" "$BROWSER" "$(pwd -P)" > told"#;
        let program = write_program(folder.path(), told);
        assert_eq!(launch_program(program, LONG_ENOUGH), Some(0));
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
        let program = write_program(folder.path(), "exec sleep 40");
        let started = Instant::now();
        assert_eq!(launch_program(program, Duration::from_millis(100)), None);
        assert!(started.elapsed() < Duration::from_secs(30));
        let program = write_program(folder.path(), "exit 3");
        assert_eq!(launch_program(program, LONG_ENOUGH), Some(3));
    }
}
