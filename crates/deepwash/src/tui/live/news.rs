use std::any::Any;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::Sender;
use std::thread::{self, JoinHandle};
use std::time::Instant;

use ratatui::crossterm::event::{Event, KeyEvent, read};

use super::panics::panic_when_a_test_asks;
use crate::tui::message::Message;

const INPUT_THREAD: &str = "deepwash-input";

#[allow(
    clippy::large_enum_variant,
    reason = "news are moved once through a channel, boxing them would buy nothing"
)]
pub enum News {
    Message(Message),
    Key(KeyEvent, Instant),
    InputLost(io::Error),
    Panicked(Box<dyn Any + Send>),
}

pub fn read_input(sender: Sender<News>) -> io::Result<()> {
    let forwarded = sender.clone();
    let forward = move || {
        panic_when_a_test_asks("input");
        loop {
            let news = match read() {
                Ok(Event::Key(key)) => News::Key(key, Instant::now()),
                Ok(Event::Mouse(mouse)) => News::Message(Message::Mouse(mouse)),
                Ok(Event::Paste(text)) => News::Message(Message::Paste(text)),
                Ok(Event::Resize(width, height)) => News::Message(Message::Resize(width, height)),
                Ok(Event::FocusGained | Event::FocusLost) => continue,
                Err(error) => News::InputLost(error),
            };
            let is_last = matches!(news, News::InputLost(_));
            if forwarded.send(news).is_err() || is_last {
                return;
            }
        }
    };
    start_task(INPUT_THREAD, sender, forward).map(|_| ())
}

pub fn start_task<Answer: Send + 'static>(
    name: &str,
    sender: Sender<News>,
    task: impl FnOnce() -> Answer + Send + 'static,
) -> io::Result<JoinHandle<Option<Answer>>> {
    let watch = move || match catch_unwind(AssertUnwindSafe(task)) {
        Ok(answer) => Some(answer),
        Err(panic) => {
            let _ = sender.send(News::Panicked(panic));
            None
        }
    };
    thread::Builder::new().name(name.into()).spawn(watch)
}
