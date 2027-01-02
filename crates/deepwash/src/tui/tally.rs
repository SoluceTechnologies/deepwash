use super::removal::Removal;
use super::text::Way;
use crate::exit::{Exit, Failure};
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
        let is_only_to_the_trash = removal.way == Way::ToTheTrash;
        let (exit, farewell) = match &removal.outcome {
            Some(Ok(report)) => {
                let findings = Findings {
                    report: Some(report.clone()),
                    ..Findings::default()
                };
                let exit = judge(&findings, removal.is_stopping);
                (
                    exit,
                    describe_report(report, is_only_to_the_trash, Painter::plain()),
                )
            }
            Some(Err(failure)) => (failure.exit, failure.message.clone()),
            None => return,
        };
        self.removals.push(exit);
        self.farewells.push(farewell.trim().into());
    }

    pub fn conclude(&self, failure_of_the_first_page: Option<&Failure>) -> Exit {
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
        failure_of_the_first_page.map_or(Exit::Success, |failure| failure.exit)
    }
}
