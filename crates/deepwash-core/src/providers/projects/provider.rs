use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use super::judge::{Judge, ProgramsReader};
use super::roots::prepare_roots;
use super::survey::Survey;
use crate::config::Config;
use crate::exec::read_other_programs;
use crate::model::{CancelToken, Provider, ProviderError, ScanEvent, Tool};
use crate::platform::resolve_path;
use crate::sanitize::escape_text;
use crate::scan::Walker;

const QUESTIONS_AT_ONCE: usize = 8;
const MEASURES_AT_ONCE: usize = 8;
const QUESTION_THREAD: &str = "deepwash-projects";
const MEASURE_THREAD: &str = "deepwash-sizes";

pub struct Projects {
    pub roots: Vec<PathBuf>,
    pub extra_names: Vec<String>,
    pub config: Config,
    pub home: PathBuf,
    pub walker: Arc<Walker>,
}

impl Provider for Projects {
    fn tool(&self) -> Tool {
        Tool::Purge
    }

    fn scan(&self, cancel: &CancelToken, events: &Sender<ScanEvent>) -> Result<(), ProviderError> {
        self.scan_knowing_programs(&read_other_programs, cancel, events)
    }
}

impl Projects {
    pub(super) fn scan_knowing_programs(
        &self,
        read_programs: ProgramsReader,
        cancel: &CancelToken,
        events: &Sender<ScanEvent>,
    ) -> Result<(), ProviderError> {
        let note = |text: String| {
            let _ = events.send(ScanEvent::Note(text));
        };
        let note_missed = |text: String| {
            let _ = events.send(ScanEvent::Missed(text));
        };
        let home = resolve_path(&self.home).unwrap_or_else(|_| self.home.clone());
        let (batch_sender, batches) = mpsc::channel();
        let (offered_sender, offered) = mpsc::channel();
        let starts = prepare_roots(&self.roots, &home, &batch_sender, events);
        drop(batch_sender);
        let roots = starts.iter().map(|(root, _)| root.clone()).collect();
        let survey = Survey::new(&home, roots, &self.extra_names);
        let judge = Judge {
            walker: &self.walker,
            cancel,
            events,
            recent_days: self.config.recent_days,
            read_programs,
            programs: OnceLock::new(),
            batches: Mutex::new(batches),
            offered: Mutex::new(offered),
        };
        let discovery = thread::scope(|scope| {
            let start_thread = |name: &str| thread::Builder::new().name(name.into());
            let _ = start_thread(MEASURE_THREAD).spawn_scoped(scope, || judge.find_programs());
            for _ in 1..QUESTIONS_AT_ONCE {
                let (judge, offered) = (&judge, offered_sender.clone());
                let _ = start_thread(QUESTION_THREAD)
                    .spawn_scoped(scope, move || judge.judge_until_the_end(&offered));
            }
            for _ in 1..MEASURES_AT_ONCE {
                let _ = start_thread(MEASURE_THREAD)
                    .spawn_scoped(scope, || judge.measure_until_the_end());
            }
            let discovery = self
                .walker
                .discover(starts, cancel, &|folder, listing, place| {
                    survey.visit(folder, listing, place)
                });
            judge.judge_until_the_end(&offered_sender);
            drop(offered_sender);
            judge.measure_until_the_end();
            discovery
        });
        stop_if_cancelled(cancel)?;
        if discovery.unreadable_folders > 0 {
            note_missed(explain_unreadable_folders(discovery.unreadable_folders));
        }
        for mount in &discovery.mounts_left_out {
            note_missed(explain_mount_left_out(mount));
        }
        if judge.find_programs().is_none() {
            note("The running programs could not be listed, so no project is selected.".into());
        }
        Ok(())
    }
}

fn stop_if_cancelled(cancel: &CancelToken) -> Result<(), ProviderError> {
    if cancel.is_cancelled() {
        return Err(ProviderError::Cancelled);
    }
    Ok(())
}

fn explain_mount_left_out(mount: &Path) -> String {
    format!(
        "'{}' is another disk or a mounted folder, so it was not searched. \
         Give its path to 'deepwash purge' to search it.",
        escape_text(mount.as_os_str())
    )
}

fn explain_unreadable_folders(count: u64) -> String {
    let folders = if count == 1 { "folder" } else { "folders" };
    format!(
        "{count} {folders} could not be read completely, because access is denied or because \
         something disappeared during the scan. Build output may be missing from this list."
    )
}
