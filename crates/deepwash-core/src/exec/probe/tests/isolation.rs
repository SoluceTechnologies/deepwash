use std::ffi::OsStr;
use std::process::Command;

use crate::exec::probe::git::{is_git_variable, isolate_git};

#[test]
fn variables_of_git_are_recognised_in_any_letter_case() {
    for name in ["GIT_DIR", "git_dir", "Git_Config_Count"] {
        assert!(is_git_variable(OsStr::new(name)), "{name}");
    }
    for name in ["PATH", "GITHUB_TOKEN", "MY_GIT_DIR"] {
        assert!(!is_git_variable(OsStr::new(name)), "{name}");
    }
}

#[test]
fn git_neither_locks_nor_asks_nor_pages_nor_translates() {
    let mut command = Command::new("git");
    isolate_git(&mut command, &[OsStr::new("ls-files")]);
    for (name, value) in [
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("LC_ALL", "C"),
    ] {
        let wanted = (OsStr::new(name), Some(OsStr::new(value)));
        assert!(command.get_envs().any(|found| found == wanted), "{name}");
    }
    assert!(command.get_args().any(|argument| argument == "--no-pager"));
}

#[test]
fn no_word_is_left_that_an_old_git_would_start_as_a_file_monitor() {
    let mut command = Command::new("git");
    isolate_git(&mut command, &[]);
    assert!(
        command
            .get_args()
            .any(|argument| argument == "core.fsmonitor=")
    );
}
