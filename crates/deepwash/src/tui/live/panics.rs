use std::env;
use std::io::{self, Write};
use std::panic;
use std::sync::{Arc, Mutex, PoisonError};

const TRIGGER_FOR_TESTS: &str = "DEEPWASH_TEST_PANIC";

#[derive(Clone, Default)]
pub struct RecordedPanics(Arc<Mutex<Vec<String>>>);

pub fn record_panics() -> RecordedPanics {
    let recorded = RecordedPanics::default();
    let recorder = recorded.clone();
    panic::set_hook(Box::new(move |panic| {
        let mut texts = recorder.0.lock().unwrap_or_else(PoisonError::into_inner);
        texts.push(panic.to_string());
    }));
    recorded
}

impl RecordedPanics {
    pub fn print(&self) {
        let texts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for text in texts.iter() {
            let _ = writeln!(
                io::stderr(),
                "error: this is a defect in Deepwash, please report it: {text}"
            );
        }
    }
}

pub fn panic_when_a_test_asks(place: &str) {
    if cfg!(debug_assertions) && env::var_os(TRIGGER_FOR_TESTS).is_some_and(|asked| asked == place)
    {
        panic!("asked by a test");
    }
}
