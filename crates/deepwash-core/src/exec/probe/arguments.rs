use std::ffi::OsStr;

use super::Program;
use crate::sanitize::clean_text;

const READ_ONLY_GIT_COMMANDS: [&str; 3] = ["check-ignore", "ls-files", "rev-parse"];
const START_OF_PATHS: &str = "--";

pub(super) fn find_risky_argument(program: Program, arguments: &[&OsStr]) -> Option<String> {
    match program {
        Program::Git => find_risky_git_argument(arguments).map(clean_text),
    }
}

fn find_risky_git_argument<'a>(arguments: &[&'a OsStr]) -> Option<&'a OsStr> {
    let Some((command, options)) = arguments.split_first() else {
        return Some(OsStr::new("no command"));
    };
    if !READ_ONLY_GIT_COMMANDS
        .iter()
        .any(|allowed| command == allowed)
    {
        return Some(command);
    }
    options
        .iter()
        .take_while(|option| **option != START_OF_PATHS)
        .find(|option| compares_contents_through_filters(option))
        .copied()
}

fn compares_contents_through_filters(option: &OsStr) -> bool {
    let option = option.to_string_lossy();
    match option.strip_prefix("--") {
        Some(long_name) => long_name.starts_with('m'),
        None => option.starts_with('-') && option.contains('m'),
    }
}
