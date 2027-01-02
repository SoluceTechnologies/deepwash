use std::sync::Arc;

use super::application_item::identify_application;
use super::computer::{Computer, look_at_this_computer};
use super::objection::Objection;
use crate::exec::OwnerTools;
use crate::model::{CancelToken, Item};
use crate::platform::Dirs;
use crate::safety::Guard;
use crate::scan::Walker;

#[derive(Clone)]
pub struct UninstallGuard {
    pub dirs: Dirs,
    pub walker: Arc<Walker>,
    pub tools: OwnerTools,
    pub cancel: CancelToken,
}

impl Guard for UninstallGuard {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        let Self {
            dirs,
            walker,
            tools,
            cancel,
        } = self;
        look_at_this_computer(dirs, walker, tools, cancel, |_, computer| {
            check_again(item, computer?).map_err(|objection| objection.to_string())
        })
    }
}

pub(super) fn check_again(item: &Item, computer: &Computer) -> Result<(), Objection> {
    if computer.cancel.is_cancelled() {
        return Err(Objection::Stopped);
    }
    let mut applications = computer.installed.applications.iter();
    let application =
        applications.find(|one| identify_application(one).is_some_and(|id| id == item.id));
    let application = application.ok_or(Objection::NotInstalled)?;
    let verdict = computer.judge(application).ok_or(Objection::NotInstalled)?;
    if computer.cancel.is_cancelled() {
        return Err(Objection::Stopped);
    }
    let risk = verdict.find_risk();
    if let Some(objection) = verdict.objection {
        return Err(objection);
    }
    if verdict.target != item.target || risk > item.risk {
        return Err(Objection::Changed);
    }
    Ok(())
}
