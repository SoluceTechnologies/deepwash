use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use super::command_item::describe_command;
use super::commands::CommandOffer;
use super::doubt::list_doubts_from_contents;
use super::item::describe;
use super::objection::Objection;
use super::offer::Offer;
use super::places::Remark;
use super::surroundings::Surroundings;
use super::survey::Survey;
use crate::exec::NotOffered;
use crate::model::{
    CancelToken, OwnerCommand, Provider, ProviderError, Risk, ScanEvent, Size, Tool,
};
use crate::parallel::share_between_threads;
use crate::platform::Dirs;
use crate::providers::folder_reasons::{
    describe_reasons, explain_unreadable_folders, identify, stop_if_cancelled,
};
use crate::rules::{Rule, RuleBook};
use crate::scan::{Measured, Walker};

pub(super) const MEASURES_AT_ONCE: usize = 8;
pub(super) const MEASURE_THREAD: &str = "deepwash-sizes";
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
        self.scan_in(
            &Surroundings::of_this_computer(self.walker.mounts()),
            cancel,
            events,
        )
    }
}

impl Caches {
    pub(super) fn scan_in(
        &self,
        surroundings: &Surroundings,
        cancel: &CancelToken,
        events: &Sender<ScanEvent>,
    ) -> Result<(), ProviderError> {
        let survey = Survey::new(&self.dirs, surroundings, cancel);
        let mut by_command = Vec::new();
        let mut reached = Vec::new();
        let mut in_use = Vec::new();
        let mut unreadable = HashSet::new();
        let mut remarks = Vec::new();
        for rule in self.rules.iterate_for(surroundings.system) {
            stop_if_cancelled(cancel)?;
            if survey.is_cleaned_by_a_command(rule) {
                by_command.push(rule);
                continue;
            }
            if let Some(reason) = survey.explain_unusable_program(rule) {
                let text = format!("{}: {reason}.", rule.name);
                let _ = events.send(if rule.owner == Some(OwnerCommand::SystemCaches) {
                    ScanEvent::Note(text)
                } else {
                    ScanEvent::Missed(text)
                });
            }
            let found = survey.search(rule);
            reached.extend(found.reached);
            in_use.extend(found.in_use);
            unreadable.extend(found.unreadable.into_iter().map(|(path, _)| path));
            remarks.extend(found.remarks);
        }
        stop_if_cancelled(cancel)?;
        let mut offers = survey.join(reached, &in_use);
        offers.retain(|offer| offer.objection != Some(Objection::MustStay));
        for offer in &offers {
            let mut item = describe(offer, survey.system());
            if offer.objection.is_none() {
                let in_it = survey.describe_trash(offer.rule, &offer.path);
                let in_it = in_it.map(|(key, value)| (key.to_string(), value));
                item.details.extend(in_it);
            }
            let _ = events.send(ScanEvent::Item(item));
        }
        let mut offered: Vec<PathBuf> = offers.iter().map(|offer| offer.path.clone()).collect();
        let (refused, available): (Vec<Offer>, Vec<Offer>) = offers
            .into_iter()
            .partition(|offer| offer.objection.is_some());
        share_between_threads(&available, MEASURES_AT_ONCE, MEASURE_THREAD, &|_, offer| {
            self.measure(offer, cancel, events);
        });
        stop_if_cancelled(cancel)?;
        offered.extend(self.offer_commands(&survey, &by_command, cancel, events)?);
        self.report_folders(&survey, &offered, &mut unreadable, cancel, events)?;
        let needs_permission = |offer: &Offer| offer.objection == Some(Objection::NeedsPermission);
        if refused.iter().any(needs_permission) {
            let _ = events.send(ScanEvent::Missed(PERMISSION_MISSING.into()));
        }
        send_notes(&survey, &unreadable, remarks, events);
        Ok(())
    }

    fn offer_commands(
        &self,
        survey: &Survey,
        rules: &[&Rule],
        cancel: &CancelToken,
        events: &Sender<ScanEvent>,
    ) -> Result<Vec<PathBuf>, ProviderError> {
        let mut offers = Vec::new();
        for rule in rules {
            match survey.find_commands(rule) {
                Ok(found) => {
                    offers.extend(found.offers);
                    for reason in found.left_alone {
                        let _ = events.send(ScanEvent::Note(format!("{}, {reason}.", rule.name)));
                    }
                    for reason in found.missing {
                        let _ = events.send(ScanEvent::Missed(format!("{}, {reason}.", rule.name)));
                    }
                }
                Err(NotOffered::NoProgram | NotOffered::NothingToDo) => {}
                Err(NotOffered::NoPlace(place)) => {
                    let _ = events.send(ScanEvent::Missed(say_that_its_place_is_missing(
                        rule, &place,
                    )));
                }
                Err(NotOffered::LeftToItsAccount(reason)) => {
                    let _ = events.send(ScanEvent::Missed(format!("{}: {reason}.", rule.name)));
                }
                Err(NotOffered::Unknown(reason)) => {
                    let note = format!(
                        "{}: nothing is offered, because what would go is not known. {reason}",
                        rule.name
                    );
                    let _ = events.send(ScanEvent::Missed(note));
                }
            }
            stop_if_cancelled(cancel)?;
        }
        share_between_threads(&offers, MEASURES_AT_ONCE, MEASURE_THREAD, &|_, offer| {
            self.measure_command(offer, cancel, events);
        });
        stop_if_cancelled(cancel)?;
        let folders = offers.iter();
        let folders = folders.flat_map(|command| command.offer.target.list_changed_folders());
        Ok(folders.map(Path::to_path_buf).collect())
    }

    fn measure_command(
        &self,
        command: &CommandOffer,
        cancel: &CancelToken,
        events: &Sender<ScanEvent>,
    ) {
        if command.objection.is_some() {
            let item = describe_command(command, &Measured::told(Size::Unknown));
            let _ = events.send(ScanEvent::Item(item));
            return;
        }
        let Some(measured) = command.measure(&self.walker, cancel) else {
            return;
        };
        if cancel.is_cancelled() || self.holds_surely_nothing(command, &measured) {
            return;
        }
        let item = describe_command(command, &measured);
        let id = item.id.clone();
        let _ = events.send(ScanEvent::Item(item));
        let doubts = command.list_doubts_from_contents(&measured);
        let may_be_preselected = command.risk == Risk::Safe
            && command.offer.row.may_be_preselected()
            && command.doubts.is_empty();
        let _ = events.send(ScanEvent::Sized {
            id,
            size: command.choose_size(measured.size),
            last_used: None,
            preselected: may_be_preselected && doubts.is_empty(),
            added_reasons: describe_reasons(&doubts),
        });
    }

    fn holds_surely_nothing(&self, command: &CommandOffer, measured: &Measured) -> bool {
        let place = command.offer.target.find_path();
        let holds_a_mount = place.is_some_and(|place| self.walker.mounts().has_mount_below(place));
        measured.size == Size::Exact(0) && measured.shared_bytes == 0 && !holds_a_mount
    }

    fn measure(&self, offer: &Offer, cancel: &CancelToken, events: &Sender<ScanEvent>) {
        if cancel.is_cancelled() {
            return;
        }
        let measured = self.walker.measure(&offer.path, cancel);
        if cancel.is_cancelled() {
            return;
        }
        let min_age_days = offer.min_age_days;
        let doubts = list_doubts_from_contents(&measured, SystemTime::now(), min_age_days);
        let _ = events.send(ScanEvent::Sized {
            id: identify(&offer.path),
            size: measured.size,
            last_used: measured.newest,
            preselected: offer.doubts.is_empty() && doubts.is_empty(),
            added_reasons: describe_reasons(&doubts),
        });
    }
}

fn say_that_its_place_is_missing(rule: &Rule, place: &Path) -> String {
    format!(
        "{}: its program is installed, but '{}' does not exist. If this program keeps its files elsewhere, Deepwash does not see them.",
        rule.name,
        place.display()
    )
}

fn tell(remark: &Remark) -> ScanEvent {
    let text = remark.to_string();
    match remark {
        Remark::StrangeVariable { .. } | Remark::NoProof { .. } | Remark::RemoteMount(_) => {
            ScanEvent::Missed(text)
        }
        Remark::Link(_) | Remark::AroundWhatMustStay(_) => ScanEvent::Note(text),
    }
}

fn send_notes(
    survey: &Survey,
    unreadable: &HashSet<PathBuf>,
    remarks: Vec<Remark>,
    events: &Sender<ScanEvent>,
) {
    if !unreadable.is_empty() {
        let note = explain_unreadable_folders(unreadable.len() as u64, "Caches");
        let _ = events.send(ScanEvent::Missed(note));
    }
    let mut told = HashSet::new();
    for remark in remarks {
        if !told.contains(&remark) {
            let _ = events.send(tell(&remark));
            told.insert(remark);
        }
    }
    if survey.has_failed_to_list_programs() {
        let _ = events.send(ScanEvent::Note(NO_PROGRAMS.into()));
    }
}
