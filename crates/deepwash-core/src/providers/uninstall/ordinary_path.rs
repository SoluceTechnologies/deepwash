use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::LeftAlone;
use crate::model::FileIdentity;
use crate::platform::{Kind, Meta, Mounts, metadata, resolve_path};

const ON_A_SERVER: &str = "it is on a server, which is never asked: it may not answer";
const ANOTHER_DISK: &str = "another disk is mounted there";
const FOLDER_IS_A_LINK: &str = "it is a link, and what it leads to may belong to something else";
const NOT_ORDINARY: &str = "it is neither a file, a folder nor a link";
const NOT_LISTED: &str = "its folder does not list it under this name";

pub(super) fn resolve_start(mounts: &Mounts, start: &Path) -> Result<PathBuf, LeftAlone> {
    refuse_a_server(mounts, start)?;
    let real = resolve_path(start).map_err(|error| explain(start, &error))?;
    refuse_a_server(mounts, &real)?;
    Ok(real)
}

fn refuse_a_server(mounts: &Mounts, folder: &Path) -> Result<(), LeftAlone> {
    let mut places = folder.ancestors();
    let mount = places.find(|place| mounts.is_mount_point(place));
    if mount.is_some_and(|mount| mounts.is_known_as_remote(mount)) {
        return Err(LeftAlone::new(folder, ON_A_SERVER));
    }
    Ok(())
}

pub(super) fn enter_folders(
    mounts: &Mounts,
    start: &Path,
    names: &[String],
) -> Result<Option<PathBuf>, LeftAlone> {
    let mut folder = start.to_path_buf();
    for name in names {
        folder.push(name);
        if mounts.is_mount_point(&folder) {
            return Err(LeftAlone::new(&folder, ANOTHER_DISK));
        }
        match look_at(&folder)?.map(|found| found.kind) {
            Some(Kind::Dir) => {}
            Some(Kind::Symlink) => return Err(LeftAlone::new(&folder, FOLDER_IS_A_LINK)),
            Some(Kind::File | Kind::Other) | None => return Ok(None),
        }
    }
    Ok(Some(folder))
}

pub(super) fn find_entry(
    mounts: &Mounts,
    start: &Path,
    names: &[String],
) -> Result<Option<PathBuf>, LeftAlone> {
    let Some((name, folders)) = names.split_last() else {
        return Ok(None);
    };
    let Some(folder) = enter_folders(mounts, start, folders)? else {
        return Ok(None);
    };
    let path = folder.join(name);
    if mounts.at_or_below(&path).is_some() {
        return Err(LeftAlone::new(&path, ANOTHER_DISK));
    }
    let Some(found) = look_at(&path)? else {
        return Ok(None);
    };
    if found.kind == Kind::Other {
        return Err(LeftAlone::new(&path, NOT_ORDINARY));
    }
    let listed = find_listed_name(&folder, name, found.identity);
    match listed.map_err(|error| explain(&folder, &error))? {
        Some(listed) => Ok(Some(folder.join(listed))),
        None => Err(LeftAlone::new(&path, NOT_LISTED)),
    }
}

fn look_at(path: &Path) -> Result<Option<Meta>, LeftAlone> {
    match metadata(path) {
        Ok(found) => Ok(Some(found)),
        Err(error) if is_missing(&error) => Ok(None),
        Err(error) => Err(explain(path, &error)),
    }
}

fn find_listed_name(
    folder: &Path,
    name: &str,
    identity: FileIdentity,
) -> io::Result<Option<OsString>> {
    let mut in_another_case = None;
    for entry in fs::read_dir(folder)? {
        let listed = entry?.file_name();
        if listed == name {
            return Ok(Some(listed));
        }
        let is_close = listed.to_string_lossy().to_lowercase() == name.to_lowercase();
        let is_same = || metadata(&folder.join(&listed)).is_ok_and(|one| one.identity == identity);
        if is_close && is_same() {
            in_another_case = Some(listed);
        }
    }
    Ok(in_another_case)
}

fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

fn explain(path: &Path, error: &io::Error) -> LeftAlone {
    LeftAlone::new(path, format!("it cannot be read: {error}"))
}
