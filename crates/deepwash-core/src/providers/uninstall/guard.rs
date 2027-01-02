use std::sync::Arc;

use super::application_item::identify_application;
use super::computer::{Computer, look_at_this_computer};
use super::objection::Objection;
use crate::applications::PackageName;
use crate::exec::{OwnerTools, fits_what_was_shown};
use crate::model::{CancelToken, Item, Target};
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
    let is_still_installed = |name: &str| {
        let source = application.source;
        let name = PackageName {
            source,
            name: name.into(),
        };
        !computer.installed.find_packages(&name).is_empty()
    };
    if risk > item.risk || !fits(&item.target, verdict.target, &is_still_installed) {
        return Err(Objection::Changed);
    }
    Ok(())
}

fn fits(shown: &Target, now: Target, is_still_installed: &dyn Fn(&str) -> bool) -> bool {
    let (mut shown, mut now) = (shown.clone(), now);
    let (Some(list_shown), Some(list_now)) = (take_list(&mut shown), take_list(&mut now)) else {
        return false;
    };
    shown == now && fits_what_was_shown(&list_shown, &list_now, is_still_installed)
}

fn take_list(target: &mut Target) -> Option<String> {
    let Target::Owner { extra, shown, .. } = target else {
        return None;
    };
    extra.truncate(1);
    shown.take()
}
