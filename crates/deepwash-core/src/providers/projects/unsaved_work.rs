use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use super::git::{
    END_OF_PATH, GitSilence, LONGEST_ANSWER, SEPARATOR, is_history_remote, simplify, write_for_git,
};
use super::git_work_tree::check_index_describes;
use super::index_entries::{IndexEntry, read_index_entries, split_at_first};
use super::open_cache::is_bare_repository;
use super::unsaved_work_error::UnsavedWork;
use super::version_control::{
    WorkingCopy, find_bare_repository, find_repository, find_working_copy, find_working_copy_above,
};
use crate::exec::{ProbeError, Program, REPOSITORY_MARK, probe};
use crate::model::CancelToken;
use crate::platform::{DirEntryMeta, Kind, metadata, read_path_from_output};
use crate::sanitize::escape_text;
use crate::scan::locking::lock;
use crate::scan::{NextFolders, Walker};

const WORKING_FOLDERS: &str = "worktrees";
const KINDS: [&[u8]; 2] = [b"blob", b"commit"];
const NO_CONFLICT: &[u8] = b"0";

pub fn refuse_unsaved_work(
    path: &Path,
    walker: &Walker,
    cancel: &CancelToken,
) -> Result<Vec<PathBuf>, UnsavedWork> {
    if path.iter().any(is_history) {
        return Err(UnsavedWork::History);
    }
    if let Some(history) = find_bare_repository(path, walker.mounts()) {
        return Err(UnsavedWork::HistoryApart(history));
    }
    let folder = path.parent().unwrap_or(path);
    if let Some(copy) = find_working_copy_above(folder, walker.mounts()) {
        return Err(copy.into());
    }
    let question = Question { walker, cancel };
    if let Some(repository) = find_repository(folder, walker.mounts()) {
        question.ask_about_a_part(&repository, path)?;
    }
    let found = metadata(path).map_err(|_| UnsavedWork::NotRead)?;
    if found.kind != Kind::Dir {
        return Ok(Vec::new());
    }
    let repositories = question.list_repositories_inside(path)?;
    for repository in &repositories {
        question.ask_about_all(repository)?;
    }
    Ok(repositories)
}

struct Question<'run> {
    walker: &'run Walker,
    cancel: &'run CancelToken,
}

impl Question<'_> {
    fn list_repositories_inside(&self, folder: &Path) -> Result<Vec<PathBuf>, UnsavedWork> {
        let found = Mutex::new(Vec::new());
        let other_system = OnceLock::new();
        let history_apart = OnceLock::new();
        let roots = vec![(folder.to_path_buf(), ())];
        let choose = |folder: &Path, listing: &[DirEntryMeta], (): &()| {
            if listing.iter().any(|entry| is_history(&entry.name)) {
                lock(&found).push(folder.to_path_buf());
            }
            if is_bare_repository(listing) {
                let _ = history_apart.set(folder.to_path_buf());
            }
            if let Some(copy) = find_working_copy(folder, listing) {
                let _ = other_system.set(copy);
            }
            let folders = listing.iter();
            let folders = folders.filter(|entry| entry.meta.kind == Kind::Dir);
            let names = folders.map(|entry| entry.name.clone());
            NextFolders {
                names: names.filter(|name| !is_history(name)).collect(),
                context: (),
            }
        };
        let discovery = self.walker.discover(roots, self.cancel, &choose);
        if let Some(copy) = other_system.into_inner() {
            return Err(WorkingCopy::into(copy));
        }
        if let Some(history) = history_apart.into_inner() {
            return Err(UnsavedWork::HistoryApart(history));
        }
        if !discovery.unreadable_folders.is_empty() || self.cancel.is_cancelled() {
            return Err(UnsavedWork::NotRead);
        }
        let mut found = std::mem::take(&mut *lock(&found));
        found.sort_unstable();
        Ok(found)
    }

    fn ask_about_a_part(&self, repository: &Path, part: &Path) -> Result<(), UnsavedWork> {
        let silent = |silence: GitSilence| UnsavedWork::silent(repository, &silence);
        let part = write_for_git(repository, part).ok_or(GitSilence::OutsideRepository);
        let part = simplify(&part.map_err(silent)?);
        self.ask_about_tracked_files(repository, &|file| is_at_or_below(&simplify(file), &part))
    }

    fn ask_about_all(&self, repository: &Path) -> Result<(), UnsavedWork> {
        self.ask_about_tracked_files(repository, &|_| true)?;
        if has_other_working_folders(repository)? {
            return Err(UnsavedWork::UsedByOthers(repository.to_path_buf()));
        }
        let arguments = ["ls-files", "-z", "--others", "--exclude-standard"];
        let others = self.ask(repository, &arguments);
        let others = others.map_err(|silence| UnsavedWork::silent(repository, &silence))?;
        let mut others = others.split(|byte| *byte == END_OF_PATH);
        let never_added = others.find(|path| !path.is_empty() && !path.ends_with(&[SEPARATOR]));
        match never_added {
            Some(file) => Err(UnsavedWork::NeverAdded {
                repository: repository.to_path_buf(),
                file: show_file(file),
            }),
            None => Ok(()),
        }
    }

    fn ask_about_tracked_files(
        &self,
        repository: &Path,
        is_wanted: &dyn Fn(&[u8]) -> bool,
    ) -> Result<(), UnsavedWork> {
        let changed = self.find_changed_file(repository, is_wanted);
        match changed.map_err(|silence| UnsavedWork::silent(repository, &silence))? {
            Some(file) => Err(UnsavedWork::NotCommitted {
                repository: repository.to_path_buf(),
                file,
            }),
            None => Ok(()),
        }
    }

    fn find_changed_file(
        &self,
        repository: &Path,
        is_wanted: &dyn Fn(&[u8]) -> bool,
    ) -> Result<Option<String>, GitSilence> {
        if is_history_remote(repository, self.walker.mounts()) {
            return Err(GitSilence::HistoryIsRemote);
        }
        let index = match check_index_describes(repository, self.cancel) {
            Err(silence @ GitSilence::NoIndex) => {
                return Err(self.explain_missing_commit(repository, silence));
            }
            index => index?,
        };
        let index_written = metadata(&index).map_err(|_| GitSilence::NoIndex)?.modified;
        let answer = self.ask(repository, &["ls-files", "-z", "--stage", "--debug"])?;
        let entries = read_index_entries(&answer).ok_or(GitSilence::Unclear)?;
        let entries: Vec<IndexEntry> = entries
            .into_iter()
            .filter(|entry| is_wanted(entry.path))
            .collect();
        if entries.is_empty() {
            return Ok(None);
        }
        let answer = self.ask(repository, &["ls-tree", "-r", "-z", "HEAD"]);
        let answer = answer.map_err(|silence| self.explain_missing_commit(repository, silence))?;
        let committed = read_committed_versions(&answer).ok_or(GitSilence::Unclear)?;
        for entry in entries {
            let is_committed = committed
                .get(entry.path)
                .is_some_and(|version| version == entry.version);
            let is_unchanged = || match metadata(&locate(repository, entry.path)?) {
                Ok(_) if entry.is_another_repository() => Some(true),
                Ok(found) => Some(entry.is_surely_unchanged(&found, index_written)),
                Err(error) => Some(error.kind() == io::ErrorKind::NotFound),
            };
            if !is_committed || is_unchanged() != Some(true) {
                return Ok(Some(show_file(entry.path)));
            }
        }
        Ok(None)
    }

    fn explain_missing_commit(&self, repository: &Path, silence: GitSilence) -> GitSilence {
        match self.ask(repository, &["rev-parse", "HEAD"]) {
            Err(GitSilence::Probe(ProbeError::Failed { .. })) => GitSilence::NothingCommitted,
            _ => silence,
        }
    }

    fn ask(&self, repository: &Path, arguments: &[&str]) -> Result<Vec<u8>, GitSilence> {
        let arguments: Vec<&OsStr> = arguments.iter().map(OsStr::new).collect();
        let folder = Some(repository);
        let answer = probe(
            Program::Git,
            &arguments,
            folder,
            LONGEST_ANSWER,
            self.cancel,
        );
        Ok(answer?)
    }
}

fn has_other_working_folders(repository: &Path) -> Result<bool, UnsavedWork> {
    let listed = fs::read_dir(repository.join(REPOSITORY_MARK).join(WORKING_FOLDERS));
    match listed {
        Ok(mut working_folders) => Ok(working_folders.next().is_some()),
        Err(error) => match error.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => Ok(false),
            _ => Err(UnsavedWork::NotRead),
        },
    }
}

fn read_committed_versions(answer: &[u8]) -> Option<HashMap<&[u8], Vec<u8>>> {
    let lines = answer.split(|byte| *byte == END_OF_PATH);
    let lines = lines.filter(|line| !line.is_empty());
    let read = |line| {
        let (version, path) = split_at_first(line, b'\t')?;
        let (mode, version) = split_at_first(version, b' ')?;
        let (kind, number) = split_at_first(version, b' ')?;
        let is_known = KINDS.contains(&kind);
        is_known.then(|| (path, [mode, number, NO_CONFLICT].join(&b' ')))
    };
    lines.map(read).collect()
}

fn locate(repository: &Path, file: &[u8]) -> Option<PathBuf> {
    Some(repository.join(read_path_from_output(file)?))
}

fn is_at_or_below(file: &[u8], folder: &[u8]) -> bool {
    let rest = file.strip_prefix(folder);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(&[SEPARATOR]))
}

fn is_history(name: impl AsRef<OsStr>) -> bool {
    name.as_ref().eq_ignore_ascii_case(REPOSITORY_MARK)
}

fn show_file(file: &[u8]) -> String {
    escape_text(String::from_utf8_lossy(file).as_ref().as_ref())
}
