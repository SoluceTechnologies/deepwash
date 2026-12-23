use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::Path;

use super::folder_listing::list_folder;
use super::git::{END_OF_PATH, LONGEST_ANSWER, SEPARATOR};
use crate::exec::{ProbeError, Program, probe_with_input};
use crate::model::CancelToken;

const NOTHING_IS_IGNORED: Option<i32> = Some(1);
const HERE: &[u8] = b"./";

pub struct Question {
    folder: Vec<u8>,
    contents: Vec<Vec<u8>>,
}

impl Question {
    pub fn about(folder: &Path, path_in_repository: &[u8]) -> Self {
        let listing = list_folder(folder).unwrap_or_default();
        let name_inside = |name: &OsStr| {
            let names = [path_in_repository, name.as_encoded_bytes()];
            names.join(&SEPARATOR)
        };
        Self {
            folder: path_in_repository.to_vec(),
            contents: listing
                .iter()
                .map(|entry| name_inside(&entry.name))
                .collect(),
        }
    }

    fn list_paths(&self) -> impl Iterator<Item = &Vec<u8>> {
        [&self.folder].into_iter().chain(&self.contents)
    }

    fn is_wholly_in(&self, ignored: &HashSet<&[u8]>) -> bool {
        let is_ignored = |path: &Vec<u8>| ignored.contains(path.as_slice());
        is_ignored(&self.folder)
            || !self.contents.is_empty() && self.contents.iter().all(is_ignored)
    }
}

pub fn find_ignored(
    repository: &Path,
    questions: &[Option<Question>],
    cancel: &CancelToken,
) -> Result<Vec<bool>, ProbeError> {
    if questions.iter().all(Option::is_none) {
        return Ok(vec![false; questions.len()]);
    }
    let arguments = ["check-ignore", "--stdin", "-z"].map(OsStr::new);
    let mut input = Vec::new();
    for path in questions.iter().flatten().flat_map(Question::list_paths) {
        input.extend_from_slice(HERE);
        input.extend_from_slice(path);
        input.push(END_OF_PATH);
    }
    let answer = probe_with_input(
        Program::Git,
        &arguments,
        Some(repository),
        LONGEST_ANSWER,
        cancel,
        input,
    );
    let answer = accept_empty_answer(answer)?;
    let ignored: HashSet<&[u8]> = answer
        .split(|byte| *byte == END_OF_PATH)
        .filter_map(|path| path.strip_prefix(HERE))
        .collect();
    Ok(questions
        .iter()
        .map(|question| {
            let question = question.as_ref();
            question.is_some_and(|question| question.is_wholly_in(&ignored))
        })
        .collect())
}

pub(super) fn accept_empty_answer(
    answer: Result<Vec<u8>, ProbeError>,
) -> Result<Vec<u8>, ProbeError> {
    match answer {
        Err(ProbeError::Failed { code, message, .. })
            if code == NOTHING_IS_IGNORED && message.is_empty() =>
        {
            Ok(Vec::new())
        }
        answer => answer,
    }
}
