use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use super::judge::Judge;
use super::roots::prepare_roots;
use super::survey::Survey;
use crate::config::Config;
use crate::model::{CancelToken, Provider, ProviderError, ScanEvent, Tool};
use crate::parallel::share_between_threads;
use crate::platform::{RunningPrograms, resolve_path};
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

pub type ProgramsReader<'a> = &'a (dyn Fn() -> Option<RunningPrograms> + Sync);

impl Provider for Projects {
    fn tool(&self) -> Tool {
        Tool::Purge
    }

    fn scan(&self, cancel: &CancelToken, events: &Sender<ScanEvent>) -> Result<(), ProviderError> {
        self.scan_knowing_programs(&RunningPrograms::read, cancel, events)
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
        let home = resolve_path(&self.home).unwrap_or_else(|_| self.home.clone());
        let (batch_sender, batches) = mpsc::channel();
        let starts = prepare_roots(&self.roots, &home, &batch_sender, &note);
        let survey = Survey::new(&home, &self.extra_names, batch_sender);
        let judge = Judge {
            walker: &self.walker,
            cancel,
            events,
            batches: Mutex::new(batches),
            offered: Mutex::default(),
        };
        let (discovery, programs) = thread::scope(|scope| {
            let start_thread = || thread::Builder::new().name(QUESTION_THREAD.into());
            let programs = start_thread().spawn_scoped(scope, read_programs);
            for _ in 1..QUESTIONS_AT_ONCE {
                let _ = start_thread().spawn_scoped(scope, || judge.judge_until_the_end());
            }
            let discovery = self
                .walker
                .discover(starts, cancel, &|folder, listing, place| {
                    survey.visit(folder, listing, place)
                });
            drop(survey);
            judge.judge_until_the_end();
            let programs =
                programs.map_or_else(|_| read_programs(), |thread| thread.join().ok().flatten());
            (discovery, programs)
        });
        stop_if_cancelled(cancel)?;
        if discovery.unreadable_folders > 0 {
            note(explain_unreadable_folders(discovery.unreadable_folders));
        }
        if programs.is_none() {
            note("The running programs could not be listed, so no project is ticked.".into());
        }
        let offered = judge.offered.lock().unwrap_or_else(PoisonError::into_inner);
        share_between_threads(&offered, MEASURES_AT_ONCE, MEASURE_THREAD, &|_, offered| {
            judge.measure(offered, programs.as_ref(), self.config.recent_days);
        });
        stop_if_cancelled(cancel)
    }
}

fn stop_if_cancelled(cancel: &CancelToken) -> Result<(), ProviderError> {
    if cancel.is_cancelled() {
        return Err(ProviderError::Cancelled);
    }
    Ok(())
}

fn explain_unreadable_folders(count: u64) -> String {
    let folders = if count == 1 { "folder" } else { "folders" };
    format!(
        "{count} {folders} could not be read completely, because access is denied or because \
         something disappeared during the scan. Build output may be missing from this list."
    )
}
