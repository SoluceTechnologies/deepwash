use std::sync::Arc;
use std::sync::mpsc::Sender;

use super::application_item::{describe_verdict, identify_application};
use super::computer::{Computer, ONLY_OF_THE_SYSTEM, look_at_this_computer};
use super::objection::Objection;
use super::verdict::Verdict;
use crate::applications::{Application, Installed, Source};
use crate::exec::OwnerTools;
use crate::model::{CancelToken, Provider, ProviderError, ScanEvent, Tool};
use crate::parallel::share_between_threads;
use crate::platform::Dirs;
use crate::providers::folder_reasons::stop_if_cancelled;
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
        look_at_this_computer(dirs, walker, tools, cancel, |installed, computer| {
            stop_if_cancelled(cancel)?;
            tell_what_root_does_not_see(tools, events);
            tell_what_is_missing(installed, events);
            match computer {
                Ok(computer) => scan_in(computer, events),
                Err(why) => list_as_not_available(installed, &why, events),
            }
            stop_if_cancelled(cancel)
        })
    }
}

pub(super) fn tell_what_root_does_not_see(tools: &OwnerTools, events: &Sender<ScanEvent>) {
    if tools.runs_as_root() {
        let _ = events.send(ScanEvent::Missed(ONLY_OF_THE_SYSTEM.into()));
    }
}

fn tell_what_is_missing(installed: &Installed, events: &Sender<ScanEvent>) {
    for note in &installed.notes {
        let _ = events.send(ScanEvent::Note(note.clone()));
    }
    for problem in &installed.unreadable {
        let _ = events.send(ScanEvent::Missed(problem.why.clone()));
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
            send(computer.judge(application), events);
            tell_size(computer, application, events);
        },
    );
}

fn list_as_not_available(installed: &Installed, why: &str, events: &Sender<ScanEvent>) {
    for application in &installed.applications {
        let objection = Objection::NothingCanBeTold(why.to_string());
        send(Verdict::stays(application, objection), events);
    }
}

fn tell_size(computer: &Computer, application: &Application, events: &Sender<ScanEvent>) {
    let place = application.place.as_deref();
    let place = place.filter(|_| application.source == Source::Bundle);
    let Some((place, id)) = place.zip(identify_application(application)) else {
        return;
    };
    let _ = events.send(ScanEvent::Sized {
        id,
        size: computer.walker.measure(place, computer.cancel).size,
        last_used: application.last_used,
        preselected: false,
        added_reasons: Vec::new(),
    });
}

fn send(verdict: Option<Verdict>, events: &Sender<ScanEvent>) {
    let Some(verdict) = verdict else {
        return;
    };
    for service in &verdict.services {
        let _ = events.send(ScanEvent::Item(service.item.clone()));
    }
    if let Some(item) = describe_verdict(verdict) {
        let _ = events.send(ScanEvent::Item(item));
    }
}
