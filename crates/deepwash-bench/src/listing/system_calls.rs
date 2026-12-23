use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::time::Duration;

use rustix::fs::{AtFlags, CWD, Mode, OFlags, fstat, fstatfs, openat, statat};

use super::folders::{FolderSet, ListedFolder};
use super::samples::Samples;
use crate::platform::{
    ALL_LISTING_ATTRIBUTES, AttributeSet, NAME_AND_TYPE_ATTRIBUTES, read_bulk_entries,
};
use crate::timing::time;

const FOLDERS_OPEN_AT_ONCE: usize = 100;
const KIBIBYTE: usize = 1024;

struct BulkPass {
    attributes: AttributeSet,
    attributes_name: &'static str,
    buffer_kibibytes: usize,
}

const PRODUCTION_PASS: BulkPass = BulkPass {
    attributes: ALL_LISTING_ATTRIBUTES,
    attributes_name: "all attributes",
    buffer_kibibytes: 32,
};

const OTHER_PASSES: [BulkPass; 3] = [
    BulkPass {
        buffer_kibibytes: 128,
        ..PRODUCTION_PASS
    },
    BulkPass {
        buffer_kibibytes: 256,
        ..PRODUCTION_PASS
    },
    BulkPass {
        attributes: NAME_AND_TYPE_ATTRIBUTES,
        attributes_name: "name and type only",
        ..PRODUCTION_PASS
    },
];

#[derive(Default)]
struct PassResult {
    open: Duration,
    describe_filesystem: Duration,
    describe_folder: Duration,
    list: Duration,
    close: Duration,
    describe_subfolders: Duration,
    list_calls: u64,
    entries: u64,
}

pub fn time_system_calls(set: &FolderSet, samples: &mut Samples) -> io::Result<String> {
    let production = run_pass(set, &PRODUCTION_PASS)?;
    let subfolders: usize = set
        .folders
        .iter()
        .map(|folder| folder.subfolder_names.len())
        .sum();
    for (name, duration) in [
        ("openat, all folders", production.open),
        ("fstatfs, all folders", production.describe_filesystem),
        ("fstat, all folders", production.describe_folder),
        ("close, all folders", production.close),
        ("fstatat, all subfolders", production.describe_subfolders),
    ] {
        samples.add(name.to_string(), duration);
    }
    let mut counts = format!("subfolders: {subfolders}\n");
    counts += &record_listing(&PRODUCTION_PASS, &production, samples);
    for pass in &OTHER_PASSES {
        counts += &record_listing(pass, &run_pass(set, pass)?, samples);
    }
    Ok(counts)
}

fn record_listing(pass: &BulkPass, result: &PassResult, samples: &mut Samples) -> String {
    let name = format!(
        "getattrlistbulk, {}, {} KiB",
        pass.attributes_name, pass.buffer_kibibytes
    );
    let count = format!("{name}: {} calls\n", result.list_calls);
    samples.add(name, result.list);
    count
}

fn run_pass(set: &FolderSet, pass: &BulkPass) -> io::Result<PassResult> {
    let mut result = PassResult::default();
    let mut buffer = vec![0; pass.buffer_kibibytes * KIBIBYTE];
    for folders in set.folders.chunks(FOLDERS_OPEN_AT_ONCE) {
        let (opened, duration) = time(|| open_folders(folders));
        let opened = opened?;
        result.open += duration;

        let (described, duration) = time(|| {
            opened
                .iter()
                .try_for_each(|folder| fstatfs(folder).map(drop))
        });
        described?;
        result.describe_filesystem += duration;

        let (described, duration) =
            time(|| opened.iter().try_for_each(|folder| fstat(folder).map(drop)));
        described?;
        result.describe_folder += duration;

        let (listed, duration) = time(|| list_folders(&opened, pass, &mut buffer, &mut result));
        listed?;
        result.list += duration;

        let (described, duration) = time(|| describe_subfolders(&opened, folders));
        described?;
        result.describe_subfolders += duration;

        let ((), duration) = time(|| drop(opened));
        result.close += duration;
    }
    if result.entries != set.entries {
        return Err(io::Error::other(format!(
            "getattrlistbulk found {} entries instead of {}",
            result.entries, set.entries
        )));
    }
    Ok(result)
}

fn open_folders(folders: &[ListedFolder]) -> io::Result<Vec<OwnedFd>> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    folders
        .iter()
        .map(|folder| Ok(openat(CWD, &folder.path, flags, Mode::empty())?))
        .collect()
}

fn list_folders(
    opened: &[OwnedFd],
    pass: &BulkPass,
    buffer: &mut [u8],
    result: &mut PassResult,
) -> io::Result<()> {
    for folder in opened {
        loop {
            let entries = read_bulk_entries(folder.as_fd(), pass.attributes, buffer)?;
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
