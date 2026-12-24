use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::marker::PhantomData;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::files::{
    KEPT_FILE_COUNT, MAXIMUM_FILE_BYTES, locate_current_file, open_private_file, prepare_files,
    report_unwritable,
};
use super::line::{Line, Phase};
use super::{JournalError, Outcome};
use crate::exec::rotate_files;
use crate::model::{Item, Size};
use crate::platform::Dirs;
use crate::run_lock::RunLock;

#[derive(Debug)]
pub struct Journal<'lock> {
    destination: Option<Destination>,
    held_lock: PhantomData<&'lock RunLock>,
}

#[derive(Debug)]
struct Destination {
    dirs: Dirs,
    run: String,
}

impl<'lock> Journal<'lock> {
    pub fn open(dirs: &Dirs, _proof_of_single_run: &'lock RunLock) -> Result<Self, JournalError> {
        prepare_files(&dirs.state, &locate_current_file(dirs))?;
        Ok(Self {
            destination: Some(Destination {
                dirs: dirs.clone(),
                run: name_run(),
            }),
            held_lock: PhantomData,
        })
    }

    pub fn disabled() -> Self {
        Self {
            destination: None,
            held_lock: PhantomData,
        }
    }

    pub fn begin(&mut self, item: &Item) -> Result<(), JournalError> {
        match &self.destination {
            Some(destination) => {
                destination.append(&Line::describe(&destination.run, Phase::Begin, item))
            }
            None => Ok(()),
        }
    }

    pub fn end(&mut self, item: &Item, outcome: &Outcome, freed: Size) -> Result<(), JournalError> {
        match &self.destination {
            Some(destination) => {
                let mut line = Line::describe(&destination.run, Phase::End, item);
                line.record_outcome(outcome, freed);
                destination.append(&line)
            }
            None => Ok(()),
        }
    }
}

impl Destination {
    fn append(&self, line: &Line) -> Result<(), JournalError> {
        let current = locate_current_file(&self.dirs);
        let fail = |source| report_unwritable(&current, source);
        let mut text = serde_json::to_vec(line).map_err(|error| fail(error.into()))?;
        text.push(b'\n');
        let mut file = open_private_file(&current)?;
        let length = file.metadata().map_err(fail)?.len();
        if length > 0 && length + text.len() as u64 > MAXIMUM_FILE_BYTES {
            drop(file);
            rotate_files(&self.dirs, &current, KEPT_FILE_COUNT)?;
            file = open_private_file(&current)?;
        } else if is_last_line_cut(&mut file, length).map_err(fail)? {
            text.insert(0, b'\n');
        }
        file.write_all(&text).map_err(fail)
    }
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
