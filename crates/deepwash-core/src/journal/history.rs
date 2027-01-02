use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::files::{list_older_files, locate_current_file, refuse_link};
use super::line::{LINE_VERSION, Line, PATH_KIND, Phase};
use super::{History, ItemRecord, JournalError, RunRecord};
use crate::platform::{Dirs, decode_raw_path};

pub fn history(dirs: &Dirs) -> Result<History, JournalError> {
    let current = locate_current_file(dirs);
    let mut collector = Collector::default();
    for file in list_older_files(&current).chain([current.clone()]) {
        refuse_link(&file)?;
        match fs::read(&file) {
            Ok(contents) => collector.read_lines(&contents),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => return Err(JournalError::Unreadable { file, source }),
        }
    }
    Ok(collector.finish())
}

#[derive(Default)]
struct Collector {
    history: History,
    run_positions: HashMap<String, usize>,
    item_positions: HashMap<(usize, String), usize>,
}

impl Collector {
    fn read_lines(&mut self, contents: &[u8]) {
        for text in contents.split(|byte| *byte == b'\n') {
            if text.is_empty() {
                continue;
            }
            match serde_json::from_slice::<Line>(text) {
                Ok(line) if line.version == LINE_VERSION => self.record(line),
                _ => self.history.unreadable_lines += 1,
            }
        }
    }

    fn record(&mut self, line: Line) {
        let time = read_time(line.time);
        let runs = &mut self.history.runs;
        let run_position = *self
            .run_positions
            .entry(line.run.clone())
            .or_insert_with(|| {
                runs.push(RunRecord {
                    run: line.run.clone(),
                    started: time,
                    items: Vec::new(),
                });
                runs.len() - 1
            });
        let items = &mut runs[run_position].items;
        let key = (run_position, line.item.clone());
        let outcome = line.read_outcome();
        let freed = line.read_freed();
        match self.item_positions.get(&key) {
            Some(&position) if line.phase == Phase::End => {
                items[position].outcome = outcome;
                items[position].freed = freed;
            }
            _ => {
                self.item_positions.insert(key, items.len());
                items.push(ItemRecord {
                    path: read_path(&line),
                    id: line.item,
                    tool: line.tool,
                    group: line.group,
                    label: line.label,
                    kind: line.kind,
                    target: line.target,
                    rule: line.rule,
                    command: line.command,
                    variables_from_environment: line.variables_from_environment,
                    time,
                    outcome,
                    freed,
                });
            }
        }
    }

    fn finish(mut self) -> History {
        self.history.runs.reverse();
        self.history
    }
}

fn read_path(line: &Line) -> Option<PathBuf> {
    if line.kind != PATH_KIND {
        return None;
    }
    match &line.target_raw {
        Some(raw) => decode_raw_path(raw.clone()),
        None => Some(PathBuf::from(&line.target)),
    }
}

fn read_time(milliseconds: u64) -> SystemTime {
    UNIX_EPOCH
        .checked_add(Duration::from_millis(milliseconds))
        .unwrap_or(UNIX_EPOCH)
}
