use std::io;
use std::path::{Path, PathBuf};

use super::Refusal;
use super::disk_place::DiskPlace;
use super::link_chain::list_spellings;
use super::link_names::{LinkNames, list_names};
use super::spelling::check_spelling;
use super::system::System;
use crate::platform::{Kind, Meta, metadata, resolve_path};

#[derive(Debug)]
pub(super) struct Location {
    pub spellings: Vec<PathBuf>,
    pub path: PathBuf,
    pub meta: Meta,
    pub place: DiskPlace,
}

pub(super) fn locate(path: &Path, link_names: &LinkNames) -> Result<Location, Refusal> {
    check_spelling(System::CURRENT, path)?;
    let mut spellings = list_item_spellings(path)?;
    let (real_path, meta) = find_real_path(path, link_names)?;
    check_spelling(System::CURRENT, &real_path)?;
    let place = DiskPlace::observe(&real_path, &meta)
        .map_err(|source| explain_read_error(&real_path, source))?;
    spellings.push(real_path.clone());
    Ok(Location {
        spellings,
        path: real_path,
        meta,
        place,
    })
}

pub(super) fn locate_root(root: &Path) -> Result<(PathBuf, Vec<PathBuf>), Refusal> {
    check_spelling(System::CURRENT, root)?;
    let refuse = |source| Refusal::UnresolvedRoot {
        root: root.to_path_buf(),
        source,
    };
    let real_root = resolve_path(root).map_err(refuse)?;
    let spellings = list_spellings(root).map_err(refuse)?;
    Ok((real_root, spellings))
}

pub(crate) fn resolve_existing_part(path: &Path) -> PathBuf {
    path.ancestors()
        .find_map(|existing| {
            let missing = path.strip_prefix(existing).ok()?;
            let resolved = resolve_path(existing).ok()?.join(missing);
            Some(resolved.components().collect())
        })
        .unwrap_or_else(|| path.to_path_buf())
}

pub(super) fn find_link_that_leads_nowhere(path: &Path) -> Option<&Path> {
    let unresolved = path
        .ancestors()
        .take_while(|part| resolve_path(part).is_err());
    unresolved.filter(|part| metadata(part).is_ok()).last()
}

pub(crate) fn explain_read_error(path: &Path, source: io::Error) -> Refusal {
    let path = path.to_path_buf();
    if source.kind() == io::ErrorKind::NotFound {
        Refusal::Gone { path }
    } else {
        Refusal::Unreadable { path, source }
    }
}

fn list_item_spellings(path: &Path) -> Result<Vec<PathBuf>, Refusal> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Ok(vec![path.to_path_buf()]);
    };
    let spellings = list_spellings(parent).map_err(|source| refuse_parent(path, source))?;
    Ok(spellings.iter().map(|folder| folder.join(name)).collect())
}

fn refuse_parent(path: &Path, source: io::Error) -> Refusal {
    Refusal::UnresolvedParent {
        path: path.to_path_buf(),
        source,
    }
}

fn find_real_path(path: &Path, link_names: &LinkNames) -> Result<(PathBuf, Meta), Refusal> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(Refusal::Protected {
            path: path.to_path_buf(),
            folder: path.to_path_buf(),
            overlap: super::Overlap::Same,
        });
    };
    let real_parent = resolve_path(parent).map_err(|source| refuse_parent(path, source))?;
    let candidate = real_parent.join(name);
    let read_meta = |path: &Path| metadata(path).map_err(|source| explain_read_error(path, source));
    let meta = read_meta(&candidate)?;
    if meta.kind == Kind::Symlink {
        check_link_is_listed(&candidate, link_names)?;
        return Ok((candidate, meta));
    }
    let real_path =
        resolve_path(&candidate).map_err(|source| explain_read_error(&candidate, source))?;
    if read_meta(&real_path)?.identity != meta.identity {
        return Err(Refusal::Replaced { path: candidate });
    }
    Ok((real_path, meta))
}

fn check_link_is_listed(link: &Path, link_names: &LinkNames) -> Result<(), Refusal> {
    let is_listed = link_names
        .is_listed(link, &list_names)
        .map_err(|source| explain_read_error(link, source))?;
    if is_listed {
        Ok(())
    } else {
        Err(Refusal::UnlistedLink {
            path: link.to_path_buf(),
        })
    }
}
