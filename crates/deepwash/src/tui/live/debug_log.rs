use std::io::{self, Write};
use std::time::{Duration, Instant};

use deepwash_core::sanitize::clean_text;

use crate::tui::explorer::ExplorerNews;
use crate::tui::message::Message;

pub struct DebugLog {
    is_wanted: bool,
    started: Instant,
    lines: Vec<String>,
    unanswered_key: Option<Instant>,
    reactions: Vec<Duration>,
}

impl DebugLog {
    pub fn open(is_wanted: bool, started: Instant) -> Self {
        Self {
            is_wanted,
            started,
            lines: Vec::new(),
            unanswered_key: None,
            reactions: Vec::new(),
        }
    }

    fn note(&mut self, what: &str) {
        if self.is_wanted {
            let elapsed = say_milliseconds(self.started.elapsed());
            self.lines.push(format!("{what} after {elapsed}"));
        }
    }

    pub fn note_msg(&mut self, message: &Message) {
        match message {
            Message::ScanWaits(tool, awaited) => {
                self.note(&format!("{}: '{awaited}'", tool.name()));
            }
            Message::Scan(tool, _) => self.note_once(&format!("{}: first item", tool.name())),
            Message::ScanDone(tool, result) => {
                let how = if result.is_ok() { "ended" } else { "failed" };
                self.note(&format!("{}: scan {how}", tool.name()));
            }
            Message::DiskRead(news) if !news.last_totals.is_empty() => {
                self.note("totals of the last time read");
            }
            Message::Explorer(ExplorerNews::Started { .. }) => self.note("analyze: walk started"),
            Message::Explorer(ExplorerNews::Ended { outcome, .. }) => {
                let how = if outcome.is_ok() { "ended" } else { "failed" };
                self.note(&format!("analyze: walk {how}"));
            }
            Message::Sampled(_) => self.note_once("status: first sample"),
            Message::HistoryRead(_) => self.note("journal read"),
            _ => {}
        }
    }

    fn note_once(&mut self, start: &str) {
        if !self.lines.iter().rev().any(|line| line.starts_with(start)) {
            self.note(start);
        }
    }

    pub fn note_key(&mut self, read_at: Instant) {
        self.unanswered_key.get_or_insert(read_at);
    }

    pub fn has_unanswered_key(&self) -> bool {
        self.unanswered_key.is_some()
    }

    pub fn note_frame(&mut self, is_first: bool) {
        if is_first {
            self.note("first frame drawn");
        }
        if let Some(read_at) = self.unanswered_key.take()
            && self.is_wanted
        {
            self.reactions.push(read_at.elapsed());
        }
    }

    pub fn print(&mut self) {
        self.reactions.sort();
        let count = self.reactions.len();
        let slowest = self.reactions.last().copied();
        let middle = self.reactions.get(count / 2).copied();
        if let (Some(slowest), Some(middle)) = (slowest, middle) {
            let (slowest, middle) = (say_milliseconds(slowest), say_milliseconds(middle));
            self.lines.push(format!(
                "from a key to the end of the drawing, {count} times: half of them within {middle}, the slowest {slowest}"
            ));
        }
        for line in self.lines.drain(..) {
            let line = clean_text(line.as_ref());
            let _ = writeln!(io::stderr(), "debug: {line}");
        }
    }
}

fn say_milliseconds(time: Duration) -> String {
    format!("{:.1} ms", time.as_secs_f64() * 1_000.0)
}

#[cfg(test)]
mod tests;
