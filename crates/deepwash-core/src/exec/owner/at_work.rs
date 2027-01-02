use std::sync::Mutex;

use crate::scan::locking::lock;

static COMMAND_AT_WORK: Mutex<Option<String>> = Mutex::new(None);

pub struct AtWork;

impl AtWork {
    pub fn note(command: String) -> Self {
        *lock(&COMMAND_AT_WORK) = Some(command);
        Self
    }
}

impl Drop for AtWork {
    fn drop(&mut self) {
        *lock(&COMMAND_AT_WORK) = None;
    }
}

pub fn find_command_at_work() -> Option<String> {
    lock(&COMMAND_AT_WORK).clone()
}
