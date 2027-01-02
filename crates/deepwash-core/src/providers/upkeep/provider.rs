use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use super::item::{Offered, describe};
use crate::exec::{NotOffered, OwnerFolders, OwnerTools};
use crate::model::{CancelToken, OwnerCommand, Provider, ProviderError, ScanEvent, Tool};
use crate::platform::Dirs;
use crate::providers::folder_reasons::stop_if_cancelled;
use crate::safety::System;
use crate::upkeep::{Finding, Need, UpkeepAction, check_upkeep};

const PATIENCE: Duration = Duration::from_secs(2);
const CHECKS_AWAITED: &str = "Some checks have not answered yet. Each of them has 10 seconds.";
const CHECKS_THREAD: &str = "deepwash-checks";

pub struct Upkeep {
    pub dirs: Dirs,
    pub tools: OwnerTools,
}

impl Provider for Upkeep {
    fn tool(&self) -> Tool {
        Tool::Optimize
    }

    fn scan(&self, cancel: &CancelToken, events: &Sender<ScanEvent>) -> Result<(), ProviderError> {
        let (sender, findings) = mpsc::channel();
        thread::scope(|scope| {
            let check = move || check_upkeep(&self.dirs, &self.tools, cancel, &sender);
            let started = thread::Builder::new()
                .name(CHECKS_THREAD.into())
                .spawn_scoped(scope, check);
            if let Err(error) = started {
                let problem = format!("a thread could not be started: {error}. Try again");
                return Err(ProviderError::Other(problem));
            }
            let mut may_tell = true;
            loop {
                match findings.recv_timeout(PATIENCE) {
                    Ok(finding) => {
                        let offered = self.offer(&finding, cancel);
                        if let Some(item) = describe(&finding, offered) {
                            let _ = events.send(ScanEvent::Item(item));
                        }
                    }
                    Err(RecvTimeoutError::Timeout) if may_tell => {
                        let _ = events.send(ScanEvent::Waits(CHECKS_AWAITED.into()));
                        may_tell = false;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            stop_if_cancelled(cancel)
        })
    }
}

impl Upkeep {
    fn offer(&self, finding: &Finding, cancel: &CancelToken) -> Option<Offered> {
        let UpkeepAction::Command { command, .. } = finding.task.action else {
            return None;
        };
        let may_be_needed = match finding.need {
            Need::Needed(_) | Need::Unknown(_) | Need::OnRequest => true,
            Need::NotNeeded(_) | Need::DoesNotApply(_) => false,
        };
        may_be_needed.then(|| offer_command(command, &self.dirs, &self.tools, cancel))
    }
}

pub(super) fn offer_command(
    command: OwnerCommand,
    dirs: &Dirs,
    tools: &OwnerTools,
    cancel: &CancelToken,
) -> Offered {
    let folders = OwnerFolders {
        home: &dirs.home,
        local_data: &dirs.home,
        only_entry: None,
    };
    let offers = tools.search(command, System::CURRENT, &folders, cancel)?;
    offers
        .found
        .into_iter()
        .next()
        .ok_or(NotOffered::NothingToDo)
}
