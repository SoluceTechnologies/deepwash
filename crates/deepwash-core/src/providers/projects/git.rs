use std::collections::HashSet;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::candidate::Candidate;
use super::git_ignored::{Question, find_ignored};
use super::git_work_tree::check_index_describes;
use crate::exec::{ProbeError, Program, REPOSITORY_MARK, probe};
use crate::model::CancelToken;
use crate::platform::{Mounts, open_ordinary_file, read_path_from_output};
use crate::providers::remote_way::leads_to_a_remote_mount;

pub const LONGEST_ANSWER: Duration = Duration::from_secs(30);
pub const SEPARATOR: u8 = b'/';
pub const END_OF_PATH: u8 = 0;
const START_OF_A_PLACE: &[u8] = b"gitdir:";
const LONGEST_LINE: u64 = 8 * 1024;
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

#[derive(Debug, thiserror::Error)]
pub enum GitSilence {
    #[error("the folder is outside the repository")]
    OutsideRepository,
    #[error("the repository describes the files of another folder")]
    AnotherFolder,
    #[error("the repository has no index, the list of the files that Git tracks")]
    NoIndex,
    #[error("its history is on a network, or given by another program, so it may never answer")]
    HistoryIsRemote,
    #[error("nothing was committed yet")]
    NothingCommitted,
    #[error("its answer could not be read")]
    Unclear,
    #[error(transparent)]
    Probe(#[from] ProbeError),
}

pub fn ask_git(
    repository: Option<&Path>,
    candidates: &[Candidate],
    mounts: &Mounts,
    cancel: &CancelToken,
) -> Vec<GitAnswer> {
    let Some(repository) = repository else {
        return vec![GitAnswer::NoRepository; candidates.len()];
    };
    ask_repository(repository, candidates, mounts, cancel)
        .unwrap_or_else(|silence| vec![GitAnswer::Unknown(silence.to_string()); candidates.len()])
}

fn ask_repository(
    repository: &Path,
    candidates: &[Candidate],
    mounts: &Mounts,
    cancel: &CancelToken,
) -> Result<Vec<GitAnswer>, GitSilence> {
    let paths = candidates
        .iter()
        .map(|candidate| write_for_git(repository, &candidate.path))
        .collect::<Option<Vec<Vec<u8>>>>()
        .ok_or(GitSilence::OutsideRepository)?;
    if is_history_remote(repository, mounts) {
        return Err(GitSilence::HistoryIsRemote);
    }
    check_index_describes(repository, cancel)?;
    let tracked = find_tracked(repository, &paths, cancel)?;
    let questions: Vec<Option<Question>> = candidates
        .iter()
        .zip(&paths)
        .zip(&tracked)
        .map(|((candidate, path), is_tracked)| {
            (!is_tracked).then(|| Question::about(&candidate.path, path, mounts))
        })
        .collect();
    let ignored = find_ignored(repository, &questions, cancel);
    let answers = tracked.into_iter().enumerate();
    Ok(answers
        .map(|(index, holds_tracked_files)| match &ignored {
            Err(error) if !holds_tracked_files => GitAnswer::Unknown(error.to_string()),
            ignored => GitAnswer::Known {
                holds_tracked_files,
                is_ignored: ignored.as_ref().is_ok_and(|ignored| ignored[index]),
            },
        })
        .collect())
}

pub fn is_history_remote(repository: &Path, mounts: &Mounts) -> bool {
    let is_remote = |path: &Path| leads_to_a_remote_mount(path, repository, mounts);
    let history = repository.join(REPOSITORY_MARK);
    is_remote(&history)
        || read_place_of_history(&history).is_some_and(|place| is_remote(&repository.join(place)))
}

fn read_place_of_history(mark: &Path) -> Option<PathBuf> {
    let mut line = Vec::new();
    let file = open_ordinary_file(mark).ok()?;
    file.take(LONGEST_LINE).read_to_end(&mut line).ok()?;
    let place = line.strip_prefix(START_OF_A_PLACE)?.trim_ascii();
    read_path_from_output(place)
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

pub fn write_for_git(repository: &Path, path: &Path) -> Option<Vec<u8>> {
    let inside = path.strip_prefix(repository).ok()?;
    let names: Vec<&[u8]> = inside.iter().map(OsStr::as_encoded_bytes).collect();
    Some(names.join(&SEPARATOR))
}

pub fn simplify(path: &[u8]) -> Vec<u8> {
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
