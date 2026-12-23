use std::io;
use std::path::Path;
use std::slice;

use super::candidate::Candidate;
use super::folder_listing::list_folder;
use super::git::{GitAnswer, ask_git};
use super::judge::ProgramsReader;
use super::objection::{Objection, find_objection};
use super::project_files::is_project;
use super::rule::{Surroundings, is_tagged_cache};
use super::rule_table::TAGGED_CACHE;
use crate::exec::{find_repository, read_other_programs};
use crate::model::{CancelToken, Item, Target};
use crate::platform::{DirEntryMeta, Kind, metadata};
use crate::safety::Guard;

#[derive(Debug, Clone, Default)]
pub struct ProjectGuard {
    pub extra_names: Vec<String>,
    pub cancel: CancelToken,
}

impl Guard for ProjectGuard {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        match &item.target {
            Target::Path { path, root, .. } => self
                .check(path, root, &read_other_programs)
                .map_err(|objection| objection.to_string()),
            Target::Docker { .. } => Err(Objection::NoMarker.to_string()),
        }
    }
}

impl ProjectGuard {
    pub(super) fn check(
        &self,
        path: &Path,
        root: &Path,
        read_programs: ProgramsReader,
    ) -> Result<(), Objection> {
        let folder = path.parent().ok_or(Objection::NoMarker)?;
        let repository = find_repository(folder);
        let candidate = self
            .examine(path, folder, root, repository.as_deref())
            .map_err(|error| Objection::Unreadable(error.to_string()))?
            .ok_or(Objection::NoMarker)?;
        for answer in ask_git(
            repository.as_deref(),
            slice::from_ref(&candidate),
            &self.cancel,
        ) {
            if let GitAnswer::Unknown(reason) = answer {
                return Err(Objection::GitSilent(reason));
            }
            if let Some(objection) = find_objection(&candidate, &answer) {
                return Err(objection);
            }
        }
        let programs = read_programs().ok_or(Objection::ProgramsUnknown)?;
        match programs.find_inside(&candidate.project) {
            Some(program) => Err(Objection::InUse(program.to_string())),
            None => Ok(()),
        }
    }

    fn examine(
        &self,
        path: &Path,
        folder: &Path,
        root: &Path,
        repository: Option<&Path>,
    ) -> io::Result<Option<Candidate>> {
        let entry = DirEntryMeta {
            name: path.file_name().unwrap_or_default().to_os_string(),
            meta: metadata(path)?,
        };
        let listing = list_folder(folder)?;
        let project = find_project(folder, root, repository)?;
        let surroundings = Surroundings {
            folder,
            listing: &listing,
            is_in_project: project.is_some(),
        };
        let rule = match surroundings.find_rule(&entry, &self.extra_names) {
            Some(rule) => rule,
            None if entry.meta.kind == Kind::Dir && is_tagged_cache(path, &list_folder(path)?) => {
                &TAGGED_CACHE
            }
            None => return Ok(None),
        };
        Ok(Some(Candidate::new(
            path.to_path_buf(),
            entry.meta,
            rule,
            &listing,
            root.into(),
            project.map(Into::into),
        )))
    }
}

fn find_project<'a>(
    folder: &'a Path,
    root: &Path,
    repository: Option<&Path>,
) -> io::Result<Option<&'a Path>> {
    let mut outermost = None;
    for ancestor in folder.ancestors() {
        let is_outside_repository = repository.is_some_and(|limit| !ancestor.starts_with(limit));
        if !ancestor.starts_with(root) || is_outside_repository {
            break;
        }
        if is_project(&list_folder(ancestor)?) {
            outermost = Some(ancestor);
        }
    }
    Ok(outermost)
}
