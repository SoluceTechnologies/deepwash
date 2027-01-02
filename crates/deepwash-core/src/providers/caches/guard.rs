use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use super::doubt::{Doubt, list_doubts_from_contents};
use super::item::read_rule_id;
use super::objection::Objection;
use super::offer::{Found, Offer, Reached};
use super::places::Remark;
use super::surroundings::Surroundings;
use super::survey::Survey;
use crate::exec::NotOffered;
use crate::model::{CancelToken, Filters, Item, Target};
use crate::platform::Dirs;
use crate::providers::folder_reasons::Reason;
use crate::rules::{Rule, RuleBook};
use crate::safety::{Guard, System};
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
        self.check(item, &Surroundings::of_this_computer(self.walker.mounts()))
            .map_err(|objection| objection.to_string())
    }

    fn list_beginnings_of_only_copies(&self, item: &Item) -> Vec<String> {
        self.list_beginnings(item, &Surroundings::of_this_computer(self.walker.mounts()))
    }
}

impl CacheGuard {
    pub(super) fn check(&self, item: &Item, surroundings: &Surroundings) -> Result<(), Objection> {
        let path = match &item.target {
            Target::Path { path, .. } => path,
            Target::Owner { .. } => return self.check_command(item, surroundings),
            Target::Docker { .. } | Target::Report { .. } => return Err(Objection::NotOffered),
        };
        let survey = Survey::new(&self.dirs, surroundings, &self.cancel).looking_only_for(path);
        let mut reached = Vec::new();
        let mut in_use = Vec::new();
        let mut cause = Objection::NotOffered;
        for rule in self.rules.iterate_for(surroundings.system) {
            if survey.is_cleaned_by_a_command(rule) {
                continue;
            }
            let found = survey.search(rule);
            if read_rule_id(item) == Some(&rule.id) {
                cause = explain_absence(&found, path);
            }
            reached.extend(found.reached);
            in_use.extend(found.in_use);
        }
        let mut offers = survey.join(reached, &in_use).into_iter();
        let offer = offers.find(|offer| is_same(item, offer, survey.system()));
        if self.cancel.is_cancelled() {
            return Err(Objection::Stopped);
        }
        let offer = offer.ok_or(cause)?;
        if let Some(objection) = offer.objection {
            return Err(objection);
        }
        if !survey.is_trash_as_shown(item, offer.rule, &offer.path) {
            return Err(Objection::TrashChanged);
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

    pub(super) fn list_beginnings(&self, item: &Item, surroundings: &Surroundings) -> Vec<String> {
        let Target::Path { path, .. } = &item.target else {
            return Vec::new();
        };
        let survey = Survey::new(&self.dirs, surroundings, &self.cancel).looking_only_for(path);
        let reaches_it = |rule: &&Rule| {
            let places = survey.locate(rule).located;
            read_rule_id(item) == Some(&rule.id) || places.iter().any(|place| place.path == *path)
        };
        let rules = self.rules.iterate_for(surroundings.system);
        let rules = rules.filter(|rule| !rule.unless_it_holds.is_empty());
        let beginnings = rules.filter(reaches_it);
        beginnings
            .flat_map(|rule| rule.unless_it_holds.clone())
            .collect()
    }

    fn check_command(&self, item: &Item, surroundings: &Surroundings) -> Result<(), Objection> {
        let place = item.find_path().unwrap_or(Path::new(""));
        let survey = Survey::new(&self.dirs, surroundings, &self.cancel).looking_only_for(place);
        let mut rules = self.rules.iterate_for(surroundings.system);
        let rule = rules.find(|rule| read_rule_id(item) == Some(&rule.id));
        let rule = rule.ok_or(Objection::NotOffered)?;
        let offers = survey.find_commands(rule).map_err(|cause| match cause {
            NotOffered::NoProgram => Objection::NotOffered,
            NotOffered::NothingToDo | NotOffered::NoPlace(_) => Objection::CommandChanged,
            NotOffered::LeftToItsAccount(reason) => Objection::CannotRun(reason),
            NotOffered::Unknown(reason) => Objection::CommandUnknown(reason),
        })?;
        if self.cancel.is_cancelled() {
            return Err(Objection::Stopped);
        }
        let mut offers = offers.offers.into_iter();
        let command = offers.find(|command| command.offer.target == item.target);
        let command = command.ok_or(Objection::CommandChanged)?;
        if let Some(objection) = command.objection {
            return Err(objection);
        }
        if survey.find_programs().is_none() {
            return Err(Objection::ProgramsUnknown);
        }
        if !item.preselected && !self.filters.are_given() {
            return Ok(());
        }
        let measured = command.measure(&self.walker, &self.cancel);
        let measured = measured.ok_or(Objection::NotOffered)?;
        let from_contents = command.list_doubts_from_contents(&measured);
        let mut doubts = command.doubts.iter().chain(&from_contents);
        if let Some(doubt) = doubts.next().filter(|_| item.preselected) {
            return Err(Objection::Doubtful(doubt.clone()));
        }
        let size = command.choose_size(measured.size);
        if !self.filters.accept(size, None, SystemTime::now()) {
            return Err(Objection::LeftOutByTheFilters);
        }
        Ok(())
    }

    fn refuse_what_changed(&self, item: &Item, offer: &Offer) -> Result<(), Objection> {
        if !item.preselected && !self.filters.are_given() {
            return Ok(());
        }
        let measured = self.walker.measure(&offer.path, &self.cancel);
        let now = SystemTime::now();
        let from_contents = list_doubts_from_contents(&measured, now, offer.min_age_days);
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

fn is_same(item: &Item, offer: &Offer, system: System) -> bool {
    let Target::Path {
        path,
        root,
        identity,
        method,
    } = &item.target
    else {
        return false;
    };
    read_rule_id(item) == Some(&offer.rule.id)
        && offer.path == *path
        && offer.root == *root
        && offer.identity == *identity
        && offer.rule.choose_method(system) == *method
}

fn explain_absence(found: &Found, path: &Path) -> Objection {
    let needs_permission = |place: &Reached| place.objection == Some(Objection::NeedsPermission);
    if found.reached.iter().any(needs_permission) {
        return Objection::NeedsPermission;
    }
    if let Some((_, reason)) = found.unreadable.first() {
        return Objection::Unreadable(reason.clone());
    }
    let mut remarks = found.remarks.iter();
    match remarks.find(|remark| explains(remark, path)) {
        Some(remark) => Objection::LeftOutByTheScan(remark.clone()),
        None => Objection::NotOffered,
    }
}

fn explains(remark: &Remark, absent: &Path) -> bool {
    match remark {
        Remark::NoProof { .. } => true,
        Remark::StrangeVariable { folder, .. } | Remark::RemoteMount(folder) => {
            absent.starts_with(folder)
        }
        Remark::Link(path) | Remark::AroundWhatMustStay(path) => absent == path,
    }
}
