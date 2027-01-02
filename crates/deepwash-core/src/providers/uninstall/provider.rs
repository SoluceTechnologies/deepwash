use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use super::application_item::{STARTS, describe_verdict};
use super::awaiting::{tell_what_is_awaited, tell_what_is_seen};
use super::computer::{Computer, ONLY_OF_THE_SYSTEM, look_at_this_computer};
use super::doubt::Doubt;
use super::objection::Objection;
use super::verdict::Verdict;
use crate::applications::{Application, Installed, Times};
use crate::exec::OwnerTools;
use crate::model::{CancelToken, Item, Plan, Provider, ProviderError, ScanEvent, Tool};
use crate::parallel::share_between_threads;
use crate::platform::Dirs;
use crate::providers::folder_reasons::{describe_reasons, find_unreadable_part, stop_if_cancelled};
use crate::scan::Walker;

const QUESTIONS_AT_ONCE: usize = 8;
const QUESTION_THREAD: &str = "deepwash-removals";

pub struct Uninstall {
    pub dirs: Dirs,
    pub walker: Arc<Walker>,
    pub tools: OwnerTools,
}

impl Provider for Uninstall {
    fn tool(&self) -> Tool {
        Tool::Uninstall
    }

    fn scan(&self, cancel: &CancelToken, events: &Sender<ScanEvent>) -> Result<(), ProviderError> {
        let Self {
            dirs,
            walker,
            tools,
        } = self;
        let times = tell_what_is_seen(events.clone(), tools.acts_as_root());
        let asked = (cancel, &times);
        let scan = |installed: &Installed, computer: Result<&Computer, String>| {
            stop_if_cancelled(cancel)?;
            tell_what_root_does_not_see(tools, events);
            tell_what_is_missing(installed, events);
            match computer {
                Ok(computer) => scan_in(computer, events),
                Err(why) => list_as_not_available(installed, &why, events),
            }
            stop_if_cancelled(cancel)
        };
        tell_what_is_awaited(&times, events, || {
            look_at_this_computer(dirs, walker, tools, asked, scan)
        })
    }

    fn list_what_was_not_shown(
        &self,
        plan: &Plan,
        gone: &[String],
        cancel: &CancelToken,
    ) -> Result<Vec<PathBuf>, String> {
        let Self {
            dirs,
            walker,
            tools,
        } = self;
        let asked = (cancel, &Times::default());
        look_at_this_computer(dirs, walker, tools, asked, |_, computer| {
            if cancel.is_cancelled() {
                return Err(Objection::Stopped.to_string());
            }
            Ok(computer?.list_what_was_not_shown(plan, gone))
        })
    }
}

pub(super) fn tell_what_root_does_not_see(tools: &OwnerTools, events: &Sender<ScanEvent>) {
    if tools.acts_as_root() {
        let _ = events.send(ScanEvent::Missed(ONLY_OF_THE_SYSTEM.into()));
    }
}

fn tell_what_is_missing(installed: &Installed, events: &Sender<ScanEvent>) {
    for note in &installed.notes {
        let _ = events.send(ScanEvent::Note(note.clone()));
    }
    let problems: BTreeSet<&str> = installed
        .unreadable
        .iter()
        .map(|one| one.why.as_str())
        .collect();
    for problem in problems {
        let _ = events.send(ScanEvent::Missed(problem.to_string()));
    }
}

pub(super) fn scan_in(computer: &Computer, events: &Sender<ScanEvent>) {
    let applications = &computer.installed.applications;
    share_between_threads(
        applications,
        QUESTIONS_AT_ONCE,
        QUESTION_THREAD,
        &|_, application| {
            if computer.cancel.is_cancelled() {
                return;
            }
            describe_all(computer, application, events);
        },
    );
    computer.tell_what_is_left_by_what_is_gone(events);
}

fn list_as_not_available(installed: &Installed, why: &str, events: &Sender<ScanEvent>) {
    for application in &installed.applications {
        let objection = Objection::NothingCanBeTold(why.to_string());
        send(Verdict::stays(application, objection), events);
    }
}

fn describe_all(computer: &Computer, application: &Application, events: &Sender<ScanEvent>) {
    let Some(verdict) = computer.judge(application) else {
        return;
    };
    let goes = verdict.objection.is_none();
    let Some(mut item) = describe_verdict(verdict) else {
        return;
    };
    let beside = computer.describe_what_is_left(application, goes);
    let before_what_starts = item.details.iter().position(|(name, _)| name == STARTS);
    let place = before_what_starts.unwrap_or(item.details.len());
    item.details.splice(place..place, beside.facts);
    let all: Vec<Item> = [item].into_iter().chain(beside.items).collect();
    for item in &all {
        let _ = events.send(ScanEvent::Item(item.clone()));
    }
    for item in &all {
        tell_size(computer, item, events);
    }
}

fn tell_size(computer: &Computer, item: &Item, events: &Sender<ScanEvent>) {
    let Some(place) = item.find_path() else {
        return;
    };
    let measured = computer.walker.measure(place, computer.cancel);
    let is_left_behind = !item.blocked_by.is_empty();
    let doubt = find_unreadable_part(&measured).filter(|_| is_left_behind);
    let doubt = doubt.map(|_| Doubt::PartlyUnreadable);
    let _ = events.send(ScanEvent::Sized {
        id: item.id.clone(),
        size: measured.size,
        last_used: item
            .last_used
            .or(measured.newest.filter(|_| is_left_behind)),
        preselected: false,
        added_reasons: describe_reasons(doubt.as_slice()),
    });
}

fn send(verdict: Option<Verdict>, events: &Sender<ScanEvent>) {
    let Some(verdict) = verdict else {
        return;
    };
    if let Some(item) = describe_verdict(verdict) {
        let _ = events.send(ScanEvent::Item(item));
    }
}
