use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::git::{GitSilence, LONGEST_ANSWER};
use crate::exec::{Program, probe};
use crate::model::CancelToken;
use crate::platform::{metadata, read_path_from_output};

const END_OF_LINE: u8 = b'\n';

pub fn check_index_describes(
    repository: &Path,
    cancel: &CancelToken,
) -> Result<PathBuf, GitSilence> {
    let arguments = ["rev-parse", "--show-toplevel", "--git-path", "index"].map(OsStr::new);
    let answer = probe(
        Program::Git,
        &arguments,
        Some(repository),
        LONGEST_ANSWER,
        cancel,
    )?;
    let (top_folder, index) = split_answer(&answer, repository).ok_or(GitSilence::AnotherFolder)?;
    let top_folder = read_path_from_output(top_folder).ok_or(GitSilence::AnotherFolder)?;
    if !is_same_folder(&top_folder, repository) {
        return Err(GitSilence::AnotherFolder);
    }
    let index = read_path_from_output(index).ok_or(GitSilence::NoIndex)?;
    let index = repository.join(index);
    if !index.is_file() {
        return Err(GitSilence::NoIndex);
    }
    Ok(index)
}

fn split_answer<'a>(answer: &'a [u8], repository: &Path) -> Option<(&'a [u8], &'a [u8])> {
    let name = repository.as_os_str().as_encoded_bytes();
    let line_ends_in_name = name.iter().filter(|byte| **byte == END_OF_LINE).count();
    let mut line_ends = answer.iter().enumerate();
    let (end, _) = line_ends
        .by_ref()
        .filter(|(_, byte)| **byte == END_OF_LINE)
        .nth(line_ends_in_name)?;
    let index = answer[end + 1..].strip_suffix(&[END_OF_LINE])?;
    Some((&answer[..end], index))
}

fn is_same_folder(one: &Path, other: &Path) -> bool {
    match (metadata(one), metadata(other)) {
        (Ok(one), Ok(other)) => one.identity == other.identity,
        _ => false,
    }
}
