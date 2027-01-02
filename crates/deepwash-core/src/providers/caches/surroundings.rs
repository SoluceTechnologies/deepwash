use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use super::unknown_folders::SMALLEST_UNKNOWN_FOLDER;
use crate::exec::{OwnerTools, read_other_programs};
use crate::platform::{
    DirEntryMeta, Meta, RunningPrograms, VariableLookup, metadata, read_dir_meta, resolve_path,
};
use crate::safety::System;

pub type EachEntry<'a> = &'a mut dyn FnMut(io::Result<DirEntryMeta>);
pub type ProgramsReader<'a> = &'a dyn Fn() -> Option<RunningPrograms>;

pub trait Disk {
    fn describe(&self, path: &Path) -> io::Result<Meta>;
    fn list(&self, folder: &Path, each: EachEntry) -> io::Result<()>;
    fn resolve(&self, path: &Path) -> io::Result<PathBuf>;
    fn read_link(&self, link: &Path) -> io::Result<PathBuf>;
    fn can_open(&self, file: &Path) -> bool;
}

pub struct RealDisk;

impl Disk for RealDisk {
    fn describe(&self, path: &Path) -> io::Result<Meta> {
        metadata(path)
    }

    fn list(&self, folder: &Path, each: EachEntry) -> io::Result<()> {
        read_dir_meta(folder, each)
    }

    fn resolve(&self, path: &Path) -> io::Result<PathBuf> {
        resolve_path(path)
    }

    fn read_link(&self, link: &Path) -> io::Result<PathBuf> {
        fs::read_link(link)
    }

    fn can_open(&self, file: &Path) -> bool {
        File::open(file).is_ok()
    }
}

pub struct Surroundings<'a> {
    pub system: System,
    pub variables: VariableLookup<'a>,
    pub disk: &'a dyn Disk,
    pub read_programs: ProgramsReader<'a>,
    pub owner_tools: OwnerTools,
    pub smallest_unknown_folder: u64,
}

impl Surroundings<'static> {
    pub fn of_this_computer() -> Self {
        Self {
            system: System::CURRENT,
            variables: &|name| env::var_os(name),
            disk: &RealDisk,
            read_programs: &read_other_programs,
            owner_tools: OwnerTools::of_this_computer(),
            smallest_unknown_folder: SMALLEST_UNKNOWN_FOLDER,
        }
    }
}
