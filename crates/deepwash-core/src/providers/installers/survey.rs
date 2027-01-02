use std::cell::OnceCell;
use std::env;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::folders::Place;
use super::integrated::Launchers;
use super::objection::Objection;
use super::signature::{InstallerKind, expect, recognise};
use crate::exec::read_other_programs;
use crate::platform::{
    Dirs, Meta, Mounts, RunningPrograms, VariableLookup, describe_open_file,
    find_date_that_no_program_sets, is_online_only, open_ordinary_file,
};
use crate::units::has_reached_age;

pub const LEAST_AGE_DAYS: u32 = 14;

pub struct Surroundings<'a> {
    pub variables: VariableLookup<'a>,
    pub read_programs: &'a dyn Fn() -> Option<RunningPrograms>,
    pub now: SystemTime,
}

impl Surroundings<'static> {
    pub fn of_this_computer() -> Self {
        Self {
            variables: &|name| env::var_os(name),
            read_programs: &read_other_programs,
            now: SystemTime::now(),
        }
    }
}

pub struct Survey<'a> {
    pub dirs: &'a Dirs,
    pub folders: &'a [PathBuf],
    pub mounts: &'a Mounts,
    pub least_age_days: u32,
    pub surroundings: &'a Surroundings<'a>,
    programs: OnceCell<Option<RunningPrograms>>,
    launchers: OnceCell<Result<Launchers<'a>, String>>,
}

pub struct Installer {
    pub path: PathBuf,
    pub root: PathBuf,
    pub kind: InstallerKind,
    pub meta: Meta,
    pub newest: SystemTime,
    pub can_be_started: bool,
    pub objection: Option<Objection>,
}

pub enum Seen {
    Installer(Box<Installer>),
    TooYoung,
    AgeUnknown,
    OnlineOnly,
    Unreadable,
    SomethingElse,
}

impl<'a> Survey<'a> {
    pub fn new(
        dirs: &'a Dirs,
        folders: &'a [PathBuf],
        mounts: &'a Mounts,
        least_age_days: u32,
        surroundings: &'a Surroundings<'a>,
    ) -> Self {
        Self {
            dirs,
            folders,
            mounts,
            least_age_days,
            surroundings,
            programs: OnceCell::new(),
            launchers: OnceCell::new(),
        }
    }

    pub fn look_at(&self, place: Place) -> Seen {
        let path = place.find_path();
        let (name, meta) = (&place.entry.name, place.entry.meta);
        if expect(name).is_none() || meta.len == 0 {
            return Seen::SomethingElse;
        }
        if is_online_only(&path, &meta) {
            return Seen::OnlineOnly;
        }
        let Ok(file) = open_ordinary_file(&path) else {
            return Seen::Unreadable;
        };
        let is_the_same = describe_open_file(&file).is_ok_and(|now| now.identity == meta.identity);
        let Some(kind) = recognise(name, &file, meta.len).filter(|_| is_the_same) else {
            return Seen::SomethingElse;
        };
        let Some(created) = meta.identity.created else {
            return Seen::AgeUnknown;
        };
        let by_the_system = find_date_that_no_program_sets(&file).unwrap_or(created);
        let newest = created.max(meta.modified).max(by_the_system);
        if !has_reached_age(newest, self.surroundings.now, self.least_age_days) {
            return Seen::TooYoung;
        }
        Seen::Installer(Box::new(Installer {
            objection: self.find_objection(&path, kind),
            can_be_started: kind == InstallerKind::AppImage && may_be_started(&file),
            root: place.root,
            path,
            kind,
            meta,
            newest,
        }))
    }

    fn find_objection(&self, path: &Path, kind: InstallerKind) -> Option<Objection> {
        let programs = self.programs.get_or_init(self.surroundings.read_programs);
        let Some(programs) = programs else {
            return Some(Objection::ProgramsUnknown);
        };
        if let Some(name) = programs.find_inside(path) {
            return Some(Objection::Running(name.into()));
        }
        if kind != InstallerKind::AppImage {
            return None;
        }
        let variables = self.surroundings.variables;
        let read = || Launchers::read(self.dirs, variables, self.folders, self.mounts);
        match self.launchers.get_or_init(read) {
            Ok(launchers) => launchers.start(path).then_some(Objection::Integrated),
            Err(reason) => Some(Objection::LaunchersUnknown(reason.clone())),
        }
    }
}

#[cfg(unix)]
fn may_be_started(file: &File) -> bool {
    use std::os::unix::fs::PermissionsExt;

    const ANYBODY_MAY_START_IT: u32 = 0o111;
    let mode = file.metadata().map(|found| found.permissions().mode());
    mode.map_or(true, |mode| mode & ANYBODY_MAY_START_IT != 0)
}

#[cfg(windows)]
fn may_be_started(_file: &File) -> bool {
    true
}
