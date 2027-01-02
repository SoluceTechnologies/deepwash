use std::io::{self, Write};
use std::process;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use deepwash_core::model::CancelToken;
use deepwash_core::platform::give_terminal_back;

use crate::exit::Exit;
use crate::run::{LEFT_AT_ONCE, say_what_goes_on};

const ANSWER_THREAD: &str = "deepwash-answer";
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Default)]
pub struct Interrupt {
    pub cancel: CancelToken,
}

#[derive(Debug, PartialEq, Eq)]
enum Reaction {
    Cancel,
    Leave,
}

impl Interrupt {
    pub fn listen(&self) {
        let listener = self.clone();
        let _ = ctrlc::set_handler(move || listener.react());
    }

    pub fn wait_for_answer(
        &self,
        read: impl FnOnce() -> io::Result<String> + Send + 'static,
    ) -> io::Result<String> {
        let (sender, answers) = mpsc::channel();
        let reader = thread::Builder::new().name(ANSWER_THREAD.into());
        reader.spawn(move || sender.send(read()))?;
        loop {
            let answer = answers.recv_timeout(TIME_BETWEEN_LOOKS);
            if self.cancel.is_cancelled() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            match answer {
                Ok(answer) => return answer,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
            }
        }
    }

    fn react(&self) {
        match self.choose_reaction() {
            Reaction::Cancel => {
                self.cancel.cancel();
                tell("\nCancelling. Press Ctrl-C again to leave at once.\n");
            }
            Reaction::Leave => {
                give_terminal_back();
                tell(&format!("\n{LEFT_AT_ONCE}\n{}", say_what_goes_on()));
                process::exit(Exit::Cancelled.code().into());
            }
        }
    }

    fn choose_reaction(&self) -> Reaction {
        if self.cancel.is_cancelled() {
            Reaction::Leave
        } else {
            Reaction::Cancel
        }
    }
}

fn tell(message: &str) {
    let _ = io::stderr().write_all(message.as_bytes());
}

#[cfg(test)]
mod tests;
