use std::sync::Arc;

use super::application_item::{VERSION, identify_application, list_items};
use super::computer::{Computer, look_at_this_computer};
use super::objection::Objection;
use super::remnant_items::is_left_by_what_is_gone;
use super::verdict::Verdict;
use crate::applications::{PackageName, Source, Times};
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
        let asked = (cancel, &Times::default());
        look_at_this_computer(dirs, walker, tools, asked, |_, computer| {
            check_again(item, computer?).map_err(|objection| objection.to_string())
        })
    }
}

pub(super) fn check_again(item: &Item, computer: &Computer) -> Result<(), Objection> {
    if computer.cancel.is_cancelled() {
        return Err(Objection::Stopped);
    }
    if is_left_by_what_is_gone(item) {
        return computer.check_remnant_again(item);
    }
    let applications = &computer.installed.applications;
    let named = applications
        .iter()
        .find(|one| identify_application(one).is_some_and(|id| id == item.id));
    let Some(application) = named else {
        return if item.blocked_by.is_empty() {
            check_service_again(item, computer)
        } else {
            computer.check_leftover_again(item)
        };
    };
    let verdict = computer.judge(application).ok_or(Objection::NotInstalled)?;
    if computer.cancel.is_cancelled() {
        return Err(Objection::Stopped);
    }
    let risk = verdict.find_risk();
    if let Some(objection) = &verdict.objection {
        return Err(objection.clone());
    }
    if application.source == Source::Bundle {
        return check_bundle_again(item, &verdict, computer);
    }
    if matches!(application.source, Source::Registered | Source::Store) {
        let is_the_same = risk <= item.risk && verdict.target == item.target;
        return is_the_same.then_some(()).ok_or(Objection::Updated);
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

fn check_bundle_again(item: &Item, now: &Verdict, computer: &Computer) -> Result<(), Objection> {
    let mut details = item.details.iter();
    let version = details.find(|(key, _)| key == VERSION);
    let version = version.map(|(_, version)| version.as_str());
    if item.target != now.target || version != now.application.version.as_deref() {
        return Err(Objection::Updated);
    }
    if item.stops_first.is_empty() {
        let place = item.find_path().ok_or(Objection::Updated)?;
        return computer.wait_until_nothing_runs_in(place);
    }
    let services = list_items(&now.services);
    let now = services.iter().map(|service| &service.target);
    let is_the_same = item.stops_first.iter().map(|one| &one.target).eq(now);
    is_the_same.then_some(()).ok_or(Objection::Updated)
}

fn check_service_again(item: &Item, computer: &Computer) -> Result<(), Objection> {
    let bundles = computer.installed.applications.iter();
    let mut bundles = bundles.filter(|one| one.source == Source::Bundle);
    let (bundle, service) = bundles
        .find_map(|bundle| {
            let services = computer.find_services_to_stop(bundle, &item.group);
            let mut services = services.into_iter();
            Some((bundle, services.find(|service| service.item.id == item.id)?))
        })
        .ok_or(Objection::NotInstalled)?;
    if service.item.target != item.target {
        return Err(Objection::Updated);
    }
    let verdict = computer.judge(bundle).ok_or(Objection::NotInstalled)?;
    verdict.objection.map_or(Ok(()), Err)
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
