use std::sync::Arc;
use std::sync::mpsc::Sender;

use super::application_item::describe_verdict;
use super::computer::{Computer, look_at_this_computer};
use super::objection::Objection;
use super::verdict::Verdict;
use crate::applications::Installed;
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
            tell_what_is_missing(installed, events);
            match computer {
                Ok(computer) => scan_in(computer, events),
                Err(why) => list_as_not_available(installed, &why, events),
            }
            stop_if_cancelled(cancel)
        })
    }
}

fn tell_what_is_missing(installed: &Installed, events: &Sender<ScanEvent>) {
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
        },
    );
}

fn list_as_not_available(installed: &Installed, why: &str, events: &Sender<ScanEvent>) {
    for application in &installed.applications {
        let objection = Objection::NothingCanBeTold(why.to_string());
        send(Verdict::stays(application, objection), events);
    }
}

fn send(verdict: Option<Verdict>, events: &Sender<ScanEvent>) {
    if let Some(item) = verdict.and_then(describe_verdict) {
        let _ = events.send(ScanEvent::Item(item));
    }
}
