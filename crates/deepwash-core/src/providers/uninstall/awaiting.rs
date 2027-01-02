use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use super::application_item::describe_verdict;
use super::judging::is_held_by_the_system;
use super::objection::Objection;
use super::verdict::Verdict;
use crate::applications::{Installed, Times};
use crate::model::ScanEvent;

const PATIENCE: Duration = Duration::from_secs(2);
const WATCHER_THREAD: &str = "deepwash-awaited";
const WHAT_GOES: &str =
    "Asking the package managers what would go with each application. This can take a while.";

pub(super) fn tell_what_is_seen(events: Sender<ScanEvent>, acts_as_root: bool) -> Times {
    Times::telling(move |installed: &Installed| {
        let listed = installed.applications.iter();
        let listed = listed.filter(|one| !acts_as_root || is_held_by_the_system(one.source));
        for application in listed {
            let verdict = Verdict::stays(application, Objection::StillLookedAt);
            if let Some(item) = verdict.and_then(describe_verdict) {
                let _ = events.send(ScanEvent::Seen(item));
            }
        }
    })
}

pub(super) fn tell_what_is_awaited<Answer>(
    times: &Times,
    events: &Sender<ScanEvent>,
    work: impl FnOnce() -> Answer,
) -> Answer {
    let (is_working, is_done) = mpsc::channel::<()>();
    thread::scope(|scope| {
        let watch = move || {
            let mut told = String::new();
            while is_done.recv_timeout(PATIENCE) == Err(RecvTimeoutError::Timeout) {
                let awaited = say_what_is_awaited(&times.list_sources_at_work());
                if awaited != told {
                    let _ = events.send(ScanEvent::Waits(awaited.clone()));
                    told = awaited;
                }
            }
        };
        let watcher = thread::Builder::new().name(WATCHER_THREAD.into());
        let _ = watcher.spawn_scoped(scope, watch);
        let answer = work();
        drop(is_working);
        answer
    })
}

pub(super) fn say_what_is_awaited(sources: &[&str]) -> String {
    match sources {
        [] => WHAT_GOES.into(),
        sources => format!(
            "Waiting for {}. The first list takes longer on a slow disk.",
            sources.join(", ")
        ),
    }
}
