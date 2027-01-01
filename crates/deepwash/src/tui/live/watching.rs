use std::io;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use deepwash_core::model::CancelToken;

use super::news::{News, start_task};
use crate::commands::Watcher;
use crate::tui::message::Message;

const WATCH_THREAD: &str = "deepwash-watch";

pub struct Watching {
    interval: Duration,
    sender: Sender<News>,
    running: Option<Watch>,
}

struct Watch {
    cancel: CancelToken,
    _ends_the_wait_when_dropped: Sender<()>,
}

impl Watching {
    pub fn new(interval: Duration, sender: Sender<News>) -> Self {
        Self {
            interval,
            sender,
            running: None,
        }
    }

    pub fn start(&mut self) -> io::Result<()> {
        self.stop();
        let (end, ended) = mpsc::channel::<()>();
        let cancel = CancelToken::new();
        let (interval, sender, own_cancel) = (self.interval, self.sender.clone(), cancel.clone());
        let watch = move || {
            let mut watcher = Watcher::new(interval);
            let mut next = Instant::now();
            loop {
                let Some(sample) = watcher.look(&own_cancel) else {
                    return;
                };
                let _ = sender.send(News::Message(Message::Sampled(sample)));
                next = (next + interval).max(Instant::now());
                let left = next.saturating_duration_since(Instant::now());
                if ended.recv_timeout(left) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        };
        start_task(WATCH_THREAD, self.sender.clone(), watch)?;
        self.running = Some(Watch {
            cancel,
            _ends_the_wait_when_dropped: end,
        });
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(watch) = self.running.take() {
            watch.cancel.cancel();
        }
    }
}

#[cfg(test)]
mod tests;
