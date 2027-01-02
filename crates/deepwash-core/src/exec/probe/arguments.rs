use std::ffi::OsStr;

use super::Program;
use super::docker::find_risky_docker_argument;
use crate::sanitize::clean_text;

const START_OF_PATHS: &str = "--";
const ONLY_FOR_ITS_ROW: &str = "a question outside the table of owner commands";

pub(super) fn find_risky_argument(program: Program, arguments: &[&OsStr]) -> Option<String> {
    match program {
        Program::Git => find_risky_git_argument(arguments),
        Program::Docker => find_risky_docker_argument(arguments),
        Program::Snap | Program::Paccache => Some(OsStr::new(ONLY_FOR_ITS_ROW)),
    }
    .map(clean_text)
}

fn find_risky_git_argument<'a>(arguments: &[&'a OsStr]) -> Option<&'a OsStr> {
    let Some((command, options)) = arguments.split_first() else {
        return Some(OsStr::new("no command"));
    };
    let Some(accepted_options) = command.to_str().and_then(list_accepted_options) else {
        return Some(command);
    };
    options
        .iter()
        .take_while(|option| **option != START_OF_PATHS)
        .filter(|option| option.as_encoded_bytes().starts_with(b"-"))
        .find(|option| {
            !accepted_options
                .iter()
                .any(|accepted| **option == *accepted)
        })
        .copied()
}

fn list_accepted_options(git_command: &str) -> Option<&'static [&'static str]> {
    match git_command {
        "check-ignore" => Some(&["-z", "-v", "--no-index", "--non-matching", "--stdin"]),
        "ls-files" => Some(&[
            "-z",
            "--cached",
            "--debug",
            "--error-unmatch",
            "--exclude-standard",
            "--others",
            "--stage",
        ]),
        "ls-tree" => Some(&["-r", "-z"]),
        "rev-parse" => Some(&["--git-path", "--show-prefix", "--show-toplevel"]),
        _ => None,
    }
}
