use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::time::Duration;

use rustix::fs::{AtFlags, CWD, Mode, OFlags, fstat, fstatfs, openat, statat};

use super::bulk_entries::{AttributeSet, read_bulk_entries};
use crate::listing::ListedFolder;
use crate::timing::time;

const FOLDERS_OPEN_AT_ONCE: usize = 100;
const KIBIBYTE: usize = 1024;

#[derive(Default)]
pub struct PassResult {
    pub open: Duration,
    pub describe_filesystem: Duration,
    pub describe_folder: Duration,
    pub list: Duration,
    pub close: Duration,
    pub describe_subfolders: Duration,
    pub list_calls: u64,
    entries: u64,
}

pub fn run_listing_pass(
    folders: &[ListedFolder],
    expected_entries: u64,
    attributes: AttributeSet,
    buffer_kibibytes: usize,
) -> io::Result<PassResult> {
    let mut result = PassResult::default();
    let mut buffer = vec![0; buffer_kibibytes * KIBIBYTE];
    for folders in folders.chunks(FOLDERS_OPEN_AT_ONCE) {
        let (opened, duration) = time(|| open_folders(folders));
        let opened = opened?;
        result.open += duration;

        let (described, duration) = time(|| {
            opened
                .iter()
                .try_for_each(|folder| fstatfs(folder).map(drop))
        });
        described.map_err(|error| name_call("fstatfs", error))?;
        result.describe_filesystem += duration;

        let (described, duration) =
            time(|| opened.iter().try_for_each(|folder| fstat(folder).map(drop)));
        described.map_err(|error| name_call("fstat", error))?;
        result.describe_folder += duration;

        let (listed, duration) =
            time(|| list_folders(&opened, attributes, &mut buffer, &mut result));
        listed.map_err(|error| name_call("getattrlistbulk", error))?;
        result.list += duration;

        let (described, duration) = time(|| describe_subfolders(&opened, folders));
        described.map_err(|error| name_call("fstatat", error))?;
        result.describe_subfolders += duration;

        let ((), duration) = time(|| drop(opened));
        result.close += duration;
    }
    if result.entries != expected_entries {
        return Err(io::Error::other(format!(
            "getattrlistbulk found {} entries instead of {expected_entries}",
            result.entries
        )));
    }
    Ok(result)
}

fn name_call(call: &str, error: impl Into<io::Error>) -> io::Error {
    let error = error.into();
    io::Error::new(error.kind(), format!("{call}: {error}"))
}

fn open_folders(folders: &[ListedFolder]) -> io::Result<Vec<OwnedFd>> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    folders
        .iter()
        .map(|folder| {
            openat(CWD, &folder.path, flags, Mode::empty())
                .map_err(|error| name_call("openat", error))
        })
        .collect()
}

fn list_folders(
    opened: &[OwnedFd],
    attributes: AttributeSet,
    buffer: &mut [u8],
    result: &mut PassResult,
) -> io::Result<()> {
    for folder in opened {
        loop {
            let entries = read_bulk_entries(folder.as_fd(), attributes, buffer)?;
            result.list_calls += 1;
            if entries == 0 {
                break;
            }
            result.entries += entries as u64;
        }
    }
    Ok(())
}

fn describe_subfolders(opened: &[OwnedFd], folders: &[ListedFolder]) -> io::Result<()> {
    for (opened_folder, folder) in opened.iter().zip(folders) {
        for name in &folder.subfolder_names {
            statat(opened_folder, name, AtFlags::SYMLINK_NOFOLLOW)?;
        }
    }
    Ok(())
}
