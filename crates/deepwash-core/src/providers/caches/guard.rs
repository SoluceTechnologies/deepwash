use std::sync::Arc;
use std::time::SystemTime;

use super::doubt::{Doubt, list_doubts_from_contents};
use super::item::read_rule_id;
use super::objection::Objection;
use super::offer::{Found, Offer};
use super::places::Remark;
use super::surroundings::Surroundings;
use super::survey::Survey;
use crate::model::{CancelToken, Filters, Item, Target};
use crate::platform::Dirs;
use crate::providers::folder_reasons::Reason;
use crate::rules::{Rule, RuleBook};
use crate::safety::Guard;
use crate::scan::Walker;

#[derive(Clone)]
pub struct CacheGuard {
    pub rules: &'static RuleBook,
    pub dirs: Dirs,
    pub filters: Filters,
    pub walker: Arc<Walker>,
    pub cancel: CancelToken,
}

impl Guard for CacheGuard {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        self.check(item, &Surroundings::of_this_computer())
            .map_err(|objection| objection.to_string())
    }
}

impl CacheGuard {
    pub(super) fn check(&self, item: &Item, surroundings: &Surroundings) -> Result<(), Objection> {
        let rule = read_rule_id(item).and_then(|id| self.rules.find(id));
        let rule = rule.ok_or(Objection::NotOffered)?;
        let survey = Survey::new(&self.dirs, surroundings);
        let offer = find_again(item, rule, survey.search(rule))?;
        if let Some(objection) = offer.objection {
            return Err(objection);
        }
        if survey.find_programs().is_none() {
            return Err(Objection::ProgramsUnknown);
        }
        let answer = self.refuse_what_changed(item, &offer);
        if self.cancel.is_cancelled() {
            return Err(Objection::Stopped);
        }
        answer
    }

    fn refuse_what_changed(&self, item: &Item, offer: &Offer) -> Result<(), Objection> {
        if !item.preselected && !self.filters.are_given() {
            return Ok(());
        }
        let measured = self.walker.measure(&offer.path, &self.cancel);
        let now = SystemTime::now();
        let from_contents = list_doubts_from_contents(&measured, now, offer.rule.min_age_days);
        let doubts = offer.doubts.iter().chain(&from_contents);
        if let Some(weightiest) = doubts.max_by_key(|doubt| doubt.weigh())
            && item.preselected
        {
            return Err(Objection::Doubtful(Doubt::clone(weightiest)));
        }
        if !self.filters.accept(measured.size, measured.newest, now) {
            return Err(Objection::LeftOutByTheFilters);
        }
        Ok(())
    }
}

fn find_again<'rules>(
    item: &Item,
    rule: &Rule,
    found: Found<'rules>,
) -> Result<Offer<'rules>, Objection> {
    let Target::Path {
        path,
        root,
        identity,
        ..
    } = &item.target
    else {
        return Err(Objection::NotOffered);
    };
    let needs_permission = |offer: &Offer| offer.objection == Some(Objection::NeedsPermission);
    let is_hidden = found.offers.iter().any(needs_permission);
    let mut offers = found.offers.into_iter();
    let same = offers
        .find(|offer| offer.path == *path && offer.root == *root && offer.identity == *identity);
    if let Some(offer) = same {
        return Ok(offer);
    }
    let mut unreadable = found.unreadable.into_iter();
    let mut remarks = found.remarks.into_iter();
    Err(if is_hidden {
        Objection::NeedsPermission
    } else if let Some((_, reason)) = unreadable.next() {
        Objection::Unreadable(reason)
    } else if let Some(remark) = remarks.find(|remark| explains(remark, item)) {
        Objection::LeftOutByTheScan(remark)
    } else if rule.versions.is_some() {
        Objection::VersionThatStays
    } else {
        Objection::NotOffered
    })
}

fn explains(remark: &Remark, item: &Item) -> bool {
    match remark {
        Remark::NoProof { .. } => true,
        Remark::Link(path) | Remark::AroundWhatMustStay(path) => {
            item.find_path() == Some(path.as_path())
        }
    }
}
