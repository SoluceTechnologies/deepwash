use std::sync::mpsc::Receiver;

use deepwash_core::exec::ApplyEvent;
use deepwash_core::model::{CancelToken, Plan, ScanEvent};

use super::results::{ResultPrinter, Results};
use crate::console::Console;

pub trait Observer: Send {
    fn note_detail(&mut self, detail: &str);
    fn note_waiting(&mut self, awaited: &str);
    fn note_found(&mut self, event: &ScanEvent);
    fn follow_removal(
        &mut self,
        plan: &Plan,
        cancel: &CancelToken,
        events: &Receiver<ApplyEvent>,
    ) -> Results;
}

impl Observer for Console<'_> {
    fn note_detail(&mut self, detail: &str) {
        self.detail(detail);
    }

    fn note_waiting(&mut self, awaited: &str) {
        self.tell(&format!("{awaited}\n"));
    }

    fn note_found(&mut self, _event: &ScanEvent) {}

    fn follow_removal(
        &mut self,
        plan: &Plan,
        cancel: &CancelToken,
        events: &Receiver<ApplyEvent>,
    ) -> Results {
        ResultPrinter::new(plan, cancel, self).collect(events)
    }
}
