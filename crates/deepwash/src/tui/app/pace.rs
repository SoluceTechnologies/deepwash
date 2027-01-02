use std::time::Duration;

const TIME_TO_READ: Duration = Duration::from_secs(1);
const PAUSE_BETWEEN_KEYS: Duration = Duration::from_millis(300);
const LONGEST_USUAL_TICK: Duration = Duration::from_millis(500);
const DEAF_AFTER_A_STOP: Duration = Duration::from_millis(250);

#[derive(Debug, Default)]
pub struct Pace {
    page_seen: Option<Duration>,
    last_press: Duration,
    pause_before_last_press: Duration,
    deaf_until: Duration,
}

impl Pace {
    pub fn note_press(&mut self, read_at: Duration) {
        self.pause_before_last_press = read_at.saturating_sub(self.last_press);
        self.last_press = self.last_press.max(read_at);
    }

    pub fn note_new_page(&mut self) {
        self.page_seen = None;
    }

    pub fn note_drawing(&mut self, now: Duration) {
        self.page_seen.get_or_insert(now);
    }

    pub fn notice_a_stop(&mut self, last_tick: Duration, now: Duration) -> bool {
        let has_stood_still = now.saturating_sub(last_tick) > LONGEST_USUAL_TICK;
        if has_stood_still {
            self.page_seen = None;
            self.deaf_until = now + DEAF_AFTER_A_STOP;
        }
        has_stood_still
    }

    pub fn is_deaf(&self, now: Duration) -> bool {
        now < self.deaf_until
    }

    pub fn is_last_press_deliberate(&self) -> bool {
        let Some(page_seen) = self.page_seen else {
            return false;
        };
        self.last_press.saturating_sub(page_seen) >= TIME_TO_READ
            && self.pause_before_last_press >= PAUSE_BETWEEN_KEYS
    }
}
