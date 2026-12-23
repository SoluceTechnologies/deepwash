use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::files::{
    KEPT_FILE_COUNT, MAXIMUM_FILE_BYTES, is_link, list_older_files, locate_current_file,
    refuse_link,
};
use super::line::{Line, Phase};
use super::{JournalError, Outcome};
use crate::exec::rotate_files;
use crate::model::Item;
use crate::platform::{Dirs, restrict_file_to_owner, restrict_folder_to_owner};

#[derive(Debug)]
pub struct Journal {
    destination: Option<Destination>,
}

#[derive(Debug)]
struct Destination {
    dirs: Dirs,
    run: String,
}

impl Journal {
    pub fn open(dirs: &Dirs) -> Result<Self, JournalError> {
        let current = locate_current_file(dirs);
        for file in list_older_files(&current).chain([current.clone()]) {
            refuse_link(&file)?;
        }
        prepare_files(&dirs.state, &current).map_err(|source| JournalError::NotWritable {
            file: current,
            source,
        })?;
        Ok(Self {
            destination: Some(Destination {
                dirs: dirs.clone(),
                run: name_run(),
            }),
        })
    }

    pub fn disabled() -> Self {
        Self { destination: None }
    }

    pub fn begin(&mut self, item: &Item) -> Result<(), JournalError> {
        match &self.destination {
            Some(destination) => {
                destination.append(&Line::describe(&destination.run, Phase::Begin, item))
            }
            None => Ok(()),
        }
    }

    pub fn end(&mut self, item: &Item, outcome: &Outcome, bytes: u64) -> Result<(), JournalError> {
        match &self.destination {
            Some(destination) => {
                let mut line = Line::describe(&destination.run, Phase::End, item);
                line.record_outcome(outcome, bytes);
                destination.append(&line)
            }
            None => Ok(()),
        }
    }
}

impl Destination {
    fn append(&self, line: &Line) -> Result<(), JournalError> {
        let current = locate_current_file(&self.dirs);
        let fail = |source| JournalError::NotWritable {
            file: current.clone(),
            source,
        };
        let mut text = serde_json::to_vec(line).map_err(|error| fail(error.into()))?;
        text.push(b'\n');
        refuse_link(&current)?;
        let mut file = open_private_file(&current).map_err(fail)?;
        let length = file.metadata().map_err(fail)?.len();
        if length > 0 && length + text.len() as u64 > MAXIMUM_FILE_BYTES {
            drop(file);
            rotate_files(&self.dirs, &current, KEPT_FILE_COUNT)?;
            file = open_private_file(&current).map_err(fail)?;
        } else if is_last_line_cut(&mut file, length).map_err(fail)? {
            text.insert(0, b'\n');
        }
        file.write_all(&text).map_err(fail)
    }
}

fn prepare_files(folder: &Path, current: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    if !is_link(folder) {
        restrict_folder_to_owner(folder)?;
    }
    for older in list_older_files(current) {
        match File::open(older) {
            Ok(file) => restrict_file_to_owner(&file)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    open_private_file(current).map(drop)
}

fn open_private_file(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(path)?;
    restrict_file_to_owner(&file)?;
    Ok(file)
}

fn is_last_line_cut(file: &mut File, length: u64) -> io::Result<bool> {
    if length == 0 {
        return Ok(false);
    }
    let mut last_byte = [0];
    file.seek(SeekFrom::Start(length - 1))?;
    file.read_exact(&mut last_byte)?;
    Ok(last_byte != *b"\n")
}

fn name_run() -> String {
    static OPENED_COUNT: AtomicU64 = AtomicU64::new(0);
    let milliseconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let sequence = OPENED_COUNT.fetch_add(1, Ordering::Relaxed);
    format!("{milliseconds}-{}-{sequence}", process::id())
}
