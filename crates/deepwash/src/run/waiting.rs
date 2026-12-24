use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use crate::console::Console;

pub const PATIENCE: Duration = Duration::from_secs(2);
const WATCHER_THREAD: &str = "deepwash-watcher";

pub fn tell_when_slow<Answer>(
    console: &mut Console,
    message: &str,
    work: impl FnOnce() -> Answer,
) -> Answer {
    let (is_working, is_done) = mpsc::channel::<()>();
    thread::scope(|scope| {
        let watch = move || {
            if is_done.recv_timeout(PATIENCE) == Err(RecvTimeoutError::Timeout) {
                console.tell(&format!("{message}\n"));
            }
        };
        let watcher = thread::Builder::new().name(WATCHER_THREAD.into());
        let _ = watcher.spawn_scoped(scope, watch);
        let answer = work();
        drop(is_working);
        answer
    })
}
