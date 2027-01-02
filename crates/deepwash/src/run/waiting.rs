use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use deepwash_core::sanitize::clean_text;

use super::Observer;

pub const PATIENCE: Duration = Duration::from_secs(2);
pub const PROTECTED_FOLDERS_AWAITED: &str = "Waiting for the protected folders of your home. \
    One may be on a server that does not answer: connect it, or unmount it.";
const WATCHER_THREAD: &str = "deepwash-watcher";

pub fn tell_when_slow<Answer>(
    observer: &mut dyn Observer,
    message: &str,
    work: impl FnOnce() -> Answer,
) -> Answer {
    act_when_slow(|| observer.note_waiting(message), work)
}

pub fn act_when_slow<Answer>(act: impl FnOnce() + Send, work: impl FnOnce() -> Answer) -> Answer {
    let (is_working, is_done) = mpsc::channel::<()>();
    thread::scope(|scope| {
        let watch = move || {
            if is_done.recv_timeout(PATIENCE) == Err(RecvTimeoutError::Timeout) {
                act();
            }
        };
        let watcher = thread::Builder::new().name(WATCHER_THREAD.into());
        let _ = watcher.spawn_scoped(scope, watch);
        let answer = work();
        drop(is_working);
        answer
    })
}

pub fn say_what_still_runs(command: &str) -> String {
    let command = clean_text(command.as_ref());
    format!("Still at work, and never cut: {command}.")
}

pub fn say_what_an_uninstallation_does(application: &str) -> String {
    let application = clean_text(application.as_ref());
    format!(
        "Still at work on {application}: asking once more what goes, or removing it. A removal that has started is never cut."
    )
}

pub fn say_what_is_awaited(label: Option<&str>) -> String {
    match label {
        Some(label) => {
            let label = clean_text(label.as_ref());
            format!("Waiting for the engine: still removing {label}.")
        }
        None => "Waiting for the engine: asking again what the containers use.".into(),
    }
}
