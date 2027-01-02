use std::ffi::OsStr;
use std::path::Path;

use crate::sanitize::clean_text;

const LETTERS_KEPT_BY_LINUX: usize = 15;
const ENDING_ON_WINDOWS: &str = ".exe";
const MARK_OF_A_REPLACED_FILE: &str = " (deleted)";

#[derive(Debug)]
pub(super) struct ProgramNames {
    process: String,
    file: Option<String>,
}

impl ProgramNames {
    pub fn read(process: &OsStr, file: Option<&Path>) -> Self {
        let file = file.and_then(Path::file_name).map(clean_text);
        Self {
            process: clean_text(process),
            file: file.map(|name| match name.strip_suffix(MARK_OF_A_REPLACED_FILE) {
                Some(replaced) => replaced.to_string(),
                None => name,
            }),
        }
    }

    pub fn shown(&self) -> &str {
        let whole = self.file.as_deref().filter(|file| {
            self.process.len() == LETTERS_KEPT_BY_LINUX && file.starts_with(&self.process)
        });
        whole.unwrap_or(&self.process)
    }

    pub fn find_one_of(&self, wanted: &[String]) -> Option<&str> {
        let is_process = |name: &String| {
            is_same_program(&self.process, name) || is_cut_by_linux(&self.process, name)
        };
        if wanted.iter().any(is_process) {
            return Some(self.shown());
        }
        let file = self.file.as_deref()?;
        let is_file = |name: &String| is_same_program(file, name);
        wanted.iter().any(is_file).then_some(file)
    }
}

fn is_same_program(found: &str, wanted: &str) -> bool {
    leave_out_ending(found).eq_ignore_ascii_case(leave_out_ending(wanted))
}

fn is_cut_by_linux(found: &str, wanted: &str) -> bool {
    let beginning = wanted.get(..LETTERS_KEPT_BY_LINUX);
    beginning.is_some_and(|beginning| found.eq_ignore_ascii_case(beginning))
}

fn leave_out_ending(name: &str) -> &str {
    let Some(length) = name.len().checked_sub(ENDING_ON_WINDOWS.len()) else {
        return name;
    };
    match name.split_at_checked(length) {
        Some((base, ending)) if ending.eq_ignore_ascii_case(ENDING_ON_WINDOWS) => base,
        _ => name,
    }
}
