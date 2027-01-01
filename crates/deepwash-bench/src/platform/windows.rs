use std::fs;
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const OPEN_FOLDERS_AND_LINKS_THEMSELVES: u32 =
    FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;

pub fn set_modification_time(path: &Path, seconds: u64) -> io::Result<()> {
    let time = UNIX_EPOCH + Duration::from_secs(seconds);
    fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(OPEN_FOLDERS_AND_LINKS_THEMSELVES)
        .open(path)?
        .set_times(fs::FileTimes::new().set_accessed(time).set_modified(time))
}

pub fn read_own_processor_time() -> io::Result<Duration> {
    let why = "the processor time is not measured on this system";
    Err(io::Error::new(io::ErrorKind::Unsupported, why))
}

pub fn add_link_outside_tree(_root: &Path) -> io::Result<()> {
    Ok(())
}

pub fn make_unreadable(_folder: &Path) -> io::Result<()> {
    Ok(())
}

pub fn make_readable(_folder: &Path) -> io::Result<()> {
    Ok(())
}

#[derive(Default)]
pub struct SizeCounter {
    summed_file_lengths: u64,
}

impl SizeCounter {
    pub fn count_entry(&mut self, metadata: &fs::Metadata) {
        if metadata.is_file() {
            self.summed_file_lengths += metadata.len();
        }
    }

    pub fn total_bytes(&self) -> u64 {
        self.summed_file_lengths
    }
}
