use super::item::{DELETES, find_upkeep_detail, write_what_it_deletes};
use super::provider::offer_command;
use crate::exec::OwnerTools;
use crate::model::{CancelToken, Item};
use crate::platform::Dirs;
use crate::safety::Guard;
use crate::upkeep::{Need, UpkeepAction, check_one_task};

const NOT_A_TASK: &str = "it is no task of this system. Scan again";
const CHANGED: &str = "its command is no longer the one that was shown. Scan again";

#[derive(Clone)]
pub struct UpkeepGuard {
    pub dirs: Dirs,
    pub tools: OwnerTools,
    pub cancel: CancelToken,
}

impl Guard for UpkeepGuard {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        let finding = check_one_task(&item.id, &self.dirs, &self.tools, &self.cancel);
        let finding = finding.ok_or(NOT_A_TASK)?;
        if self.cancel.is_cancelled() {
            return Err("the run was cancelled".into());
        }
        let UpkeepAction::Command { command, .. } = finding.task.action else {
            return Err(NOT_A_TASK.into());
        };
        match finding.need {
            Need::Needed(_) => {}
            Need::NotNeeded(answer) | Need::DoesNotApply(answer) => {
                return Err(format!("it is not needed any more: {answer}"));
            }
            Need::Unknown(answer) if item.preselected => {
                return Err(format!(
                    "it is not known any more whether it is needed: {answer}"
                ));
            }
            Need::Unknown(_) | Need::OnRequest => {}
        }
        let deleted = write_what_it_deletes(&finding.deletes);
        if let Some(deleted) = deleted.filter(|now| find_upkeep_detail(item, DELETES) != Some(now))
        {
            return Err(format!(
                "its command would delete {deleted}, which was not shown so. Scan again"
            ));
        }
        let offered = offer_command(command, &self.dirs, &self.tools, &self.cancel);
        let is_the_same = offered.is_ok_and(|offer| offer.target == item.target);
        is_the_same.then_some(()).ok_or_else(|| CHANGED.into())
    }
}
