use std::sync::mpsc::{Receiver, Sender};

use deepwash_core::exec::ApplyEvent;
use deepwash_core::model::{CancelToken, Plan, ScanEvent, Tool};

use super::news::News;
use crate::run::{ItemResult, Observer, Results};
use crate::tui::message::Message;
use crate::tui::text;

pub struct Reporter {
    pub tool: Tool,
    pub sender: Sender<News>,
}

impl Reporter {
    pub fn send(&self, message: Message) {
        let _ = self.sender.send(News::Message(message));
    }
}

impl Observer for Reporter {
    fn note_detail(&mut self, detail: &str) {
        self.send(Message::ScanWaits(
            self.tool,
            text::say_what_the_scan_does(detail),
        ));
    }

    fn note_waiting(&mut self, awaited: &str) {
        self.send(Message::ScanWaits(self.tool, awaited.into()));
    }

    fn note_found(&mut self, event: &ScanEvent) {
        self.send(Message::Scan(self.tool, event.clone()));
    }

    fn follow_removal(
        &mut self,
        _plan: &Plan,
        _cancel: &CancelToken,
        events: &Receiver<ApplyEvent>,
    ) -> Results {
        let mut results = Results::new();
        for event in events {
            if let ApplyEvent::Finished { id, outcome, freed } = &event {
                let result = ItemResult {
                    outcome: outcome.clone(),
                    freed: *freed,
                };
                results.insert(id.clone(), result);
            }
            self.send(Message::Apply(event));
        }
        results
    }
}
