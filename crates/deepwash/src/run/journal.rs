use deepwash_core::journal::Journal;
use deepwash_core::platform::Dirs;

use super::lock::TakenLock;
use crate::exit::Failure;

pub struct OpenedJournal<'lock> {
    pub journal: Journal<'lock>,
    pub problem: Option<String>,
}

pub fn open_journal<'lock>(
    dirs: &Dirs,
    taken: &'lock TakenLock,
    may_go_without: bool,
    will_ask: bool,
) -> Result<OpenedJournal<'lock>, Failure> {
    let Some(held) = &taken.held else {
        return Ok(OpenedJournal {
            journal: Journal::disabled(),
            problem: taken.problem.clone(),
        });
    };
    match Journal::open(dirs, held) {
        Ok(journal) => Ok(OpenedJournal {
            journal,
            problem: None,
        }),
        Err(error) if may_go_without || will_ask => Ok(OpenedJournal {
            journal: Journal::disabled(),
            problem: Some(error.to_string()),
        }),
        Err(error) => Err(Failure::refused(format!(
            "{error}. To remove without writing what was removed, add --no-journal"
        ))),
    }
}
