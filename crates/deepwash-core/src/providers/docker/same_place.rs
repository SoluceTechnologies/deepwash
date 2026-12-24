use std::fs;
use std::path::Path;

use super::address::{Address, name_of_pipe};
use crate::model::FileIdentity;
use crate::platform::{metadata, resolve_path};

const PIPES: &str = r"\\.\pipe\";

#[derive(Debug, PartialEq, Eq)]
pub enum Place {
    File(FileIdentity),
    Pipe(String),
    Unidentified(Address),
}

pub fn find_place(address: &Address) -> Place {
    match address {
        Address::Socket(path) => identify_file(Path::new(path))
            .map_or_else(|| Place::Unidentified(address.clone()), Place::File),
        Address::Pipe(path) => Place::Pipe(path.to_lowercase()),
        Address::Tcp(_) | Address::Ssh(_) => Place::Unidentified(address.clone()),
    }
}

pub fn is_present(address: &Address) -> bool {
    match address {
        Address::Socket(path) => fs::metadata(path).is_ok(),
        Address::Pipe(path) => address.is_local() && is_pipe_listed(path),
        Address::Tcp(_) | Address::Ssh(_) => false,
    }
}

fn identify_file(path: &Path) -> Option<FileIdentity> {
    let real_path = resolve_path(path).ok()?;
    metadata(&real_path).ok().map(|found| found.identity)
}

fn is_pipe_listed(path: &str) -> bool {
    let (Some(wanted), Ok(pipes)) = (name_of_pipe(path), fs::read_dir(PIPES)) else {
        return false;
    };
    let mut names = pipes.flatten().map(|pipe| pipe.file_name());
    names.any(|name| name.to_string_lossy().eq_ignore_ascii_case(wanted))
}
