use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::unknown_folders::SMALLEST_UNKNOWN_FOLDER;
use crate::exec::{OwnerTools, read_other_programs};
use crate::platform::{
    Meta, Mounts, RunningPrograms, VariableLookup, metadata, open_ordinary_file, resolve_path,
};
use crate::safety::System;
use crate::scan::{Folder, Listed, list_folder};

pub type EachEntry<'a> = &'a mut dyn FnMut(Listed);
pub type ProgramsReader<'a> = &'a dyn Fn() -> Option<RunningPrograms>;

pub trait Disk {
    fn describe(&self, path: &Path) -> io::Result<Meta>;
    fn list(&self, folder: &Path, mounts: &Mounts, each: EachEntry) -> io::Result<()>;
    fn resolve(&self, path: &Path) -> io::Result<PathBuf>;
    fn read_link(&self, link: &Path) -> io::Result<PathBuf>;
    fn can_open(&self, file: &Path) -> bool;
}

pub struct RealDisk;

impl Disk for RealDisk {
    fn describe(&self, path: &Path) -> io::Result<Meta> {
        metadata(path)
    }

    fn list(&self, folder: &Path, mounts: &Mounts, mut each: EachEntry) -> io::Result<()> {
        list_folder(
            &Folder::start(folder.to_path_buf(), mounts),
            mounts,
            &mut each,
        )
    }

    fn resolve(&self, path: &Path) -> io::Result<PathBuf> {
        resolve_path(path)
    }

    fn read_link(&self, link: &Path) -> io::Result<PathBuf> {
        fs::read_link(link)
    }

    fn can_open(&self, file: &Path) -> bool {
        open_ordinary_file(file).is_ok()
    }
}

pub struct Surroundings<'a> {
    pub system: System,
    pub variables: VariableLookup<'a>,
    pub disk: &'a dyn Disk,
    pub mounts: &'a Mounts,
    pub read_programs: ProgramsReader<'a>,
    pub owner_tools: OwnerTools,
    pub smallest_unknown_folder: u64,
}

impl<'a> Surroundings<'a> {
    pub fn of_this_computer(mounts: &'a Mounts) -> Self {
        Self {
            system: System::CURRENT,
            variables: &|name| env::var_os(name),
            disk: &RealDisk,
            mounts,
            read_programs: &read_other_programs,
            owner_tools: OwnerTools::of_this_computer(),
            smallest_unknown_folder: SMALLEST_UNKNOWN_FOLDER,
        }
    }
}
