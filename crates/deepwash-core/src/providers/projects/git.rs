use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

use super::candidate::Candidate;
use crate::exec::{ProbeError, Program, probe, probe_with_input};
use crate::model::CancelToken;

const LONGEST_ANSWER: Duration = Duration::from_secs(30);
const NOTHING_IS_IGNORED: Option<i32> = Some(1);
const SEPARATOR: u8 = b'/';
const END_OF_PATH: u8 = 0;
const OUTSIDE_REPOSITORY: &str = "the folder is outside the repository";
const ANY_NAME_OUTSIDE_ASCII: &[u8] = b"?";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitAnswer {
    NoRepository,
    Known {
        holds_tracked_files: bool,
        is_ignored: bool,
    },
    Unknown(String),
}

pub fn ask_git(
    repository: Option<&Path>,
    candidates: &[Candidate],
    cancel: &CancelToken,
) -> Vec<GitAnswer> {
    let Some(repository) = repository else {
        return vec![GitAnswer::NoRepository; candidates.len()];
    };
    let paths: Option<Vec<Vec<u8>>> = candidates
        .iter()
        .map(|candidate| write_for_git(repository, &candidate.path))
        .collect();
    let Some(paths) = paths else {
        return vec![GitAnswer::Unknown(OUTSIDE_REPOSITORY.to_string()); candidates.len()];
    };
    let tracked = match find_tracked(repository, &paths, cancel) {
        Ok(tracked) => tracked,
        Err(error) => return vec![GitAnswer::Unknown(error.to_string()); candidates.len()],
    };
    let questions: Vec<&[u8]> = candidates
        .iter()
        .zip(&paths)
        .zip(&tracked)
        .filter(|((candidate, _), is_tracked)| candidate.rule.must_be_ignored && !**is_tracked)
        .map(|((_, path), _)| path.as_slice())
        .collect();
    let ignored = find_ignored(repository, &questions, cancel);
    candidates
        .iter()
        .zip(&paths)
        .zip(tracked)
        .map(|((candidate, path), holds_tracked_files)| {
            let needs_ignored = candidate.rule.must_be_ignored && !holds_tracked_files;
            match &ignored {
                Err(error) if needs_ignored => GitAnswer::Unknown(error.to_string()),
                _ => GitAnswer::Known {
                    holds_tracked_files,
                    is_ignored: ignored.as_ref().is_ok_and(|paths| paths.contains(path)),
                },
            }
        })
        .collect()
}

fn find_tracked(
    repository: &Path,
    paths: &[Vec<u8>],
    cancel: &CancelToken,
) -> Result<Vec<bool>, ProbeError> {
    let arguments = ["ls-files", "-z"].map(OsStr::new);
    let index = probe(
        Program::Git,
        &arguments,
        Some(repository),
        LONGEST_ANSWER,
        cancel,
    )?;
    let folders: Vec<Vec<u8>> = paths.iter().map(|path| simplify(path)).collect();
    let known: HashSet<&[u8]> = folders.iter().map(Vec::as_slice).collect();
    let mut tracked: HashSet<Vec<u8>> = HashSet::new();
    for file in index.split(|byte| *byte == END_OF_PATH) {
        let file = simplify(file);
        let ends = file.iter().enumerate();
        let ends = ends.filter(|(_, byte)| **byte == SEPARATOR);
        for end in ends.map(|(end, _)| end).chain([file.len()]) {
            if known.contains(&file[..end]) && !tracked.contains(&file[..end]) {
                tracked.insert(file[..end].to_vec());
            }
        }
    }
    Ok(folders
        .iter()
        .map(|folder| tracked.contains(folder))
        .collect())
}

fn find_ignored(
    repository: &Path,
    paths: &[&[u8]],
    cancel: &CancelToken,
) -> Result<HashSet<Vec<u8>>, ProbeError> {
    if paths.is_empty() {
        return Ok(HashSet::new());
    }
    let arguments = ["check-ignore", "--stdin", "-z"].map(OsStr::new);
    let mut question = Vec::new();
    for path in paths {
        question.extend_from_slice(b"./");
        question.extend_from_slice(path);
        question.push(END_OF_PATH);
    }
    let answer = probe_with_input(
        Program::Git,
        &arguments,
        Some(repository),
        LONGEST_ANSWER,
        cancel,
        question,
    );
    read_ignored(answer)
}

pub(super) fn read_ignored(
    answer: Result<Vec<u8>, ProbeError>,
) -> Result<HashSet<Vec<u8>>, ProbeError> {
    match answer {
        Ok(answer) => Ok(answer
            .split(|byte| *byte == END_OF_PATH)
            .filter_map(|path| path.strip_prefix(b"./"))
            .map(<[u8]>::to_vec)
            .collect()),
        Err(ProbeError::Failed { code, message, .. })
            if code == NOTHING_IS_IGNORED && message.is_empty() =>
        {
            Ok(HashSet::new())
        }
        Err(error) => Err(error),
    }
}

fn write_for_git(repository: &Path, path: &Path) -> Option<Vec<u8>> {
    let inside = path.strip_prefix(repository).ok()?;
    let names: Vec<&[u8]> = inside.iter().map(OsStr::as_encoded_bytes).collect();
    Some(names.join(&SEPARATOR))
}

fn simplify(path: &[u8]) -> Vec<u8> {
    if path.is_ascii() {
        return path.to_ascii_lowercase();
    }
    let names: Vec<Vec<u8>> = path
        .split(|byte| *byte == SEPARATOR)
        .map(|name| match name.is_ascii() {
            true => name.to_ascii_lowercase(),
            false => ANY_NAME_OUTSIDE_ASCII.to_vec(),
        })
        .collect();
    names.join(&SEPARATOR)
}
