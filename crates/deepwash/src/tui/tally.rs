use super::list::Phase;
use super::removal::Removal;
use crate::exit::Exit;
use crate::out::text::{Painter, describe_report};
use crate::run::{Findings, judge};

#[derive(Debug, Default)]
pub struct Tally {
    pub farewells: Vec<String>,
    removals: Vec<Exit>,
    is_interrupted: bool,
}

impl Tally {
    pub fn note_interruption(&mut self) {
        self.is_interrupted = true;
    }

    pub fn note_removal(&mut self, removal: &Removal) {
        let (exit, farewell) = match &removal.outcome {
            Some(Ok(report)) => {
                let findings = Findings {
                    report: Some(report.clone()),
                    ..Findings::default()
                };
                let exit = judge(&findings, removal.is_stopping);
                (exit, describe_report(report, Painter::plain()))
            }
            Some(Err(failure)) => (failure.exit, failure.message.clone()),
            None => return,
        };
        self.removals.push(exit);
        self.farewells.push(farewell.trim().into());
    }

    pub fn conclude(&self, first_scan: Option<&Phase>) -> Exit {
        let rank = |exit: &Exit| match exit {
            Exit::Cancelled => 5,
            Exit::SomeFailed => 4,
            Exit::Refused => 3,
            Exit::Unavailable => 2,
            Exit::BadUsage => 1,
            Exit::Success => 0,
        };
        if self.is_interrupted {
            return Exit::Cancelled;
        }
        if let Some(worst) = self.removals.iter().copied().max_by_key(rank) {
            return worst;
        }
        match first_scan {
            Some(Phase::Failed(failure)) => failure.exit,
            _ => Exit::Success,
        }
    }
}
