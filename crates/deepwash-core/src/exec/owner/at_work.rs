use std::sync::{Arc, Mutex};

use crate::scan::locking::lock;

static COMMANDS_AT_WORK: Mutex<Vec<Arc<String>>> = Mutex::new(Vec::new());

pub struct AtWork(Arc<String>);

impl AtWork {
    pub fn note(command: String) -> Self {
        let command = Arc::new(command);
        lock(&COMMANDS_AT_WORK).push(Arc::clone(&command));
        Self(command)
    }
}

impl Drop for AtWork {
    fn drop(&mut self) {
        lock(&COMMANDS_AT_WORK).retain(|command| !Arc::ptr_eq(command, &self.0));
    }
}

pub fn list_commands_at_work() -> Vec<String> {
    let commands = lock(&COMMANDS_AT_WORK);
    commands.iter().map(|command| (**command).clone()).collect()
}
