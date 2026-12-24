use std::time::Duration;

const TIME_TO_READ: Duration = Duration::from_secs(1);
const PAUSE_BETWEEN_KEYS: Duration = Duration::from_millis(300);

#[derive(Debug, Default)]
pub struct Pace {
    stage_opened: Duration,
    last_press: Duration,
    pause_before_last_press: Duration,
}

impl Pace {
    pub fn note_press(&mut self, now: Duration) {
        self.pause_before_last_press = now.saturating_sub(self.last_press);
        self.last_press = now;
    }

    pub fn note_stage(&mut self, now: Duration) {
        self.stage_opened = now;
    }

    pub fn is_last_press_deliberate(&self) -> bool {
        self.last_press.saturating_sub(self.stage_opened) >= TIME_TO_READ
            && self.pause_before_last_press >= PAUSE_BETWEEN_KEYS
    }
}
