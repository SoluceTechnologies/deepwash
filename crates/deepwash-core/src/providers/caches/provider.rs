use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use super::doubt::{describe_doubts, list_doubts_from_contents};
use super::item::{describe, identify};
use super::objection::Objection;
use super::offer::{Offer, keep_the_most_careful};
use super::places::Remark;
use super::surroundings::Surroundings;
use super::survey::Survey;
use crate::model::{CancelToken, Provider, ProviderError, ScanEvent, Tool};
use crate::parallel::share_between_threads;
use crate::platform::Dirs;
use crate::rules::RuleBook;
use crate::scan::Walker;

const MEASURES_AT_ONCE: usize = 8;
const MEASURE_THREAD: &str = "deepwash-sizes";
const NO_PROGRAMS: &str = "The running programs could not be listed, so no cache is selected.";
const PERMISSION_MISSING: &str = "macOS hides the folders of some programs, so caches may be \
    missing from this list. Allow Full Disk Access for this terminal in System Settings, \
    Privacy & Security, then scan again.";

pub struct Caches {
    pub rules: &'static RuleBook,
    pub dirs: Dirs,
    pub walker: Arc<Walker>,
}

impl Provider for Caches {
    fn tool(&self) -> Tool {
        Tool::Clean
    }

    fn scan(&self, cancel: &CancelToken, events: &Sender<ScanEvent>) -> Result<(), ProviderError> {
        self.scan_in(&Surroundings::of_this_computer(), cancel, events)
    }
}

impl Caches {
    pub(super) fn scan_in(
        &self,
        surroundings: &Surroundings,
        cancel: &CancelToken,
        events: &Sender<ScanEvent>,
    ) -> Result<(), ProviderError> {
        let survey = Survey::new(&self.dirs, surroundings);
        let mut offers = Vec::new();
        let mut unreadable = HashSet::new();
        let mut remarks = Vec::new();
        for rule in self.rules.iterate_for(surroundings.system) {
            stop_if_cancelled(cancel)?;
            let found = survey.search(rule);
            offers.extend(found.offers);
            unreadable.extend(found.unreadable.into_iter().map(|(path, _)| path));
            remarks.extend(found.remarks);
        }
        let offers = keep_the_most_careful(offers);
        for offer in &offers {
            let _ = events.send(ScanEvent::Item(describe(offer)));
        }
        let (refused, available): (Vec<Offer>, Vec<Offer>) = offers
            .into_iter()
            .partition(|offer| offer.objection.is_some());
        share_between_threads(&available, MEASURES_AT_ONCE, MEASURE_THREAD, &|_, offer| {
            self.measure(offer, cancel, events);
        });
        stop_if_cancelled(cancel)?;
        let needs_permission = |offer: &Offer| offer.objection == Some(Objection::NeedsPermission);
        if refused.iter().any(needs_permission) {
            let _ = events.send(ScanEvent::Missed(PERMISSION_MISSING.into()));
        }
        send_notes(&survey, &unreadable, remarks, events);
        Ok(())
    }

    fn measure(&self, offer: &Offer, cancel: &CancelToken, events: &Sender<ScanEvent>) {
        if cancel.is_cancelled() {
            return;
        }
        let measured = self.walker.measure(&offer.path, cancel);
        if cancel.is_cancelled() {
            return;
        }
        let min_age_days = offer.rule.min_age_days;
        let doubts = list_doubts_from_contents(&measured, SystemTime::now(), min_age_days);
        let _ = events.send(ScanEvent::Sized {
            id: identify(&offer.path),
            size: measured.size,
            last_used: measured.newest,
            preselected: offer.doubts.is_empty() && doubts.is_empty(),
            added_reasons: describe_doubts(&doubts),
        });
    }
}

fn stop_if_cancelled(cancel: &CancelToken) -> Result<(), ProviderError> {
    if cancel.is_cancelled() {
        return Err(ProviderError::Cancelled);
    }
    Ok(())
}

fn send_notes(
    survey: &Survey,
    unreadable: &HashSet<PathBuf>,
    remarks: Vec<Remark>,
    events: &Sender<ScanEvent>,
) {
    if !unreadable.is_empty() {
        let note = explain_unreadable_folders(unreadable.len());
        let _ = events.send(ScanEvent::Missed(note));
    }
    let mut told = HashSet::new();
    for remark in remarks {
        if !told.contains(&remark) {
            let _ = events.send(ScanEvent::Note(remark.to_string()));
            told.insert(remark);
        }
    }
    if survey.has_failed_to_list_programs() {
        let _ = events.send(ScanEvent::Note(NO_PROGRAMS.into()));
    }
}

fn explain_unreadable_folders(count: usize) -> String {
    let folders = if count == 1 { "folder" } else { "folders" };
    format!(
        "{count} {folders} could not be read, because access is denied or because something \
         disappeared during the scan. Caches may be missing from this list."
    )
}
