use std::io::{self, Write};
use std::process;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use deepwash_core::model::CancelToken;

use crate::exit::Exit;

#[derive(Debug, Clone, Default)]
pub struct Interrupt {
    pub cancel: CancelToken,
    is_waiting_for_an_answer: Arc<AtomicBool>,
}

#[derive(Debug, PartialEq, Eq)]
enum Reaction {
    Cancel,
    Leave(&'static str),
}

impl Interrupt {
    pub fn listen(&self) {
        let listener = self.clone();
        let _ = ctrlc::set_handler(move || listener.react());
    }

    pub fn wait_for_answer<Answer>(&self, read: impl FnOnce() -> Answer) -> Answer {
        self.is_waiting_for_an_answer.store(true, Ordering::SeqCst);
        let answer = read();
        self.is_waiting_for_an_answer.store(false, Ordering::SeqCst);
        answer
    }

    fn react(&self) {
        match self.choose_reaction() {
            Reaction::Cancel => {
                self.cancel.cancel();
                tell("\nCancelling. Press Ctrl-C again to leave at once.\n");
            }
            Reaction::Leave(message) => {
                tell(message);
                process::exit(Exit::Cancelled.code().into());
            }
        }
    }

    fn choose_reaction(&self) -> Reaction {
        if self.cancel.is_cancelled() {
            return Reaction::Leave(
                "\nStopped at once. 'deepwash history' shows what was being removed.\n",
            );
        }
        if self.is_waiting_for_an_answer.load(Ordering::SeqCst) {
            return Reaction::Leave("\nCancelled. Nothing was removed.\n");
        }
        Reaction::Cancel
    }
}

fn tell(message: &str) {
    let _ = io::stderr().write_all(message.as_bytes());
}

#[cfg(test)]
mod tests;
