use std::collections::BTreeSet;
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use super::bundles::describe_bundle;
use super::computer::Computer;
use super::doubt::Doubt;
use super::objection::Objection;
use super::shared::read_trace;
use super::{LeftAlone, Remnant, Search, Tie};
use crate::applications::{Identifier, TraceKind};
use crate::model::{Item, Risk, ScanEvent, State, Tool, WhyNotAvailable};
use crate::parallel::share_between_threads;
use crate::platform::metadata;
use crate::providers::PATH;
use crate::providers::folder_reasons::{describe_reasons, find_unreadable_part, identify};
use crate::sanitize::clean_text;
use crate::scan::Measured;
use crate::units::has_reached_age;

pub const LEFT_BY_WHAT_IS_GONE: &str = "Left behind by applications that are gone";
const EVERY_TRACE: [TraceKind; 4] = [
    TraceKind::BundleIdentifier,
    TraceKind::FlatpakData,
    TraceKind::SnapData,
    TraceKind::StoreData,
];
const IDENTIFIER: &str = "Identifier";
const IN_PLACE_OF_THE_IDENTIFIER: &str = "{}";
const LEAST_AGE_DAYS: u32 = 30;
const SEARCHES_AT_ONCE: usize = 8;
const SEARCH_THREAD: &str = "deepwash-remnants";
const LIST_NOT_COMPLETE: &str = "What applications that are gone left behind is not listed, because the list of installed applications is not complete.";

pub fn is_left_by_what_is_gone(item: &Item) -> bool {
    item.tool == Tool::Uninstall && item.group == LEFT_BY_WHAT_IS_GONE
}

impl Search<'_> {
    fn list_names_in_the_places_of(
        &self,
        trace: TraceKind,
        problems: &mut Vec<LeftAlone>,
    ) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for place in self.list_places_of(trace) {
            let name = place.path.rsplit('/').next().unwrap_or_default();
            let ending = name.strip_prefix(IN_PLACE_OF_THE_IDENTIFIER);
            let written = ending.and_then(|ending| Some((place.write("")?, ending)));
            let Some((written, ending)) = written.filter(|_| place.tie == Tie::Identifier) else {
                continue;
            };
            let listed = self
                .find_folder_of(&written)
                .and_then(|folder| folder.map(|folder| self.disk.list(&folder)).transpose());
            match listed {
                Ok(listed) => {
                    let found = listed.iter().flat_map(|names| names.iter());
                    let found = found.filter_map(|name| name.to_str()?.strip_suffix(ending));
                    let found = found.filter(|text| name_trace(trace, text).is_well_formed());
                    names.extend(found.map(str::to_string));
                }
                Err(problem) => problems.push(problem),
            }
        }
        names
    }
}

impl Computer<'_> {
    pub(super) fn tell_what_is_left_by_what_is_gone(&self, events: &Sender<ScanEvent>) {
        if self.tools.acts_as_root() {
            return;
        }
        let mut problems = Vec::new();
        let mut wanted = Vec::new();
        let mut is_unclear = false;
        for trace in EVERY_TRACE {
            let names = self
                .search
                .list_names_in_the_places_of(trace, &mut problems);
            if self.installed.can_tell_what_is_gone(trace) {
                wanted.extend(names.into_iter().map(|name| name_trace(trace, &name)));
            } else {
                is_unclear |= !names.is_empty();
            }
        }
        if is_unclear {
            let _ = events.send(ScanEvent::Missed(LIST_NOT_COMPLETE.into()));
        }
        if let Some(first) = problems.first() {
            let places = problems.iter();
            let places =
                places.map(|problem| format!("'{}'", clean_text(problem.path.as_os_str())));
            let places = places.collect::<BTreeSet<String>>().into_iter();
            let places = places.collect::<Vec<String>>().join(", ");
            let _ = events.send(ScanEvent::Missed(format!(
                "What applications that are gone left behind may be missing from the list. Not searched: {places}. Reason: {}",
                first.why
            )));
        }
        share_between_threads(
            &wanted,
            SEARCHES_AT_ONCE,
            SEARCH_THREAD,
            &|_, identifier| {
                for item in self.describe_remnants(identifier).0 {
                    let _ = events.send(ScanEvent::Item(item));
                }
            },
        );
    }

    fn describe_remnants(&self, identifier: &Identifier) -> (Vec<Item>, Vec<LeftAlone>) {
        let remnants = self.search.find_left_by_what_is_gone(identifier);
        let measure = |remnant: Remnant| {
            let measured = self.walker.measure(&remnant.path, self.cancel);
            (remnant, measured)
        };
        let found: Vec<(Remnant, Measured)> = remnants.shown.into_iter().map(measure).collect();
        if self.cancel.is_cancelled() {
            return (Vec::new(), Vec::new());
        }
        let now = SystemTime::now();
        let is_old = |(_, measured): &(Remnant, Measured)| {
            let newest = measured.newest;
            let newest = newest.filter(|_| find_unreadable_part(measured).is_none());
            newest.is_some_and(|newest| has_reached_age(newest, now, LEAST_AGE_DAYS))
        };
        let are_old = found.iter().all(is_old);
        let items = found
            .iter()
            .filter_map(|(remnant, measured)| self.describe_remnant(remnant, measured, are_old));
        (items.collect(), remnants.left_alone)
    }

    fn describe_remnant(
        &self,
        remnant: &Remnant,
        measured: &Measured,
        is_old: bool,
    ) -> Option<Item> {
        let path = &remnant.path;
        let (_, text) = read_trace(&remnant.identifier)?;
        let running = self.programs.map(|programs| programs.find_inside(path));
        let objection = match running {
            None => Some(Objection::ProgramsUnknown),
            Some(Some(program)) => Some(Objection::Running(program.to_string())),
            Some(None) => (!is_old).then_some(Objection::PerhapsRecent),
        };
        let state = objection.map_or(State::Available, |objection| {
            let short = objection.say_in_short();
            State::Skipped(WhyNotAvailable::new(objection.to_string(), short))
        });
        Some(Item {
            id: identify(path),
            tool: Tool::Uninstall,
            group: LEFT_BY_WHAT_IS_GONE.into(),
            label: text.to_string(),
            details: vec![
                (IDENTIFIER.into(), text.to_string()),
                (PATH.into(), clean_text(path.as_os_str())),
            ],
            reasons_not_ticked: describe_reasons(&[Doubt::PerhapsStillInUse]),
            target: describe_bundle(path, metadata(path).ok()?.identity),
            size: measured.size,
            risk: Risk::Data,
            preselected: false,
            state,
            last_used: measured.newest,
            blocked_by: Vec::new(),
            stops_first: Vec::new(),
        })
    }

    pub(super) fn check_remnant_again(&self, item: &Item) -> Result<(), Objection> {
        let text = &item.details.first().ok_or(Objection::Updated)?.1;
        for trace in EVERY_TRACE {
            let (items, left_alone) = self.describe_remnants(&name_trace(trace, text));
            let now = items.into_iter().find(|now| now.id == item.id);
            if let Some(now) = now {
                let is_the_same = now.target == item.target && now.details == item.details;
                return match now.state {
                    State::Skipped(why) | State::Protected(why) => Err(Objection::Stays(why.text)),
                    State::Available => is_the_same.then_some(()).ok_or(Objection::Updated),
                };
            }
            let mut left_alone = left_alone.into_iter();
            if let Some(stays) = left_alone.find(|one| Some(one.path.as_path()) == item.find_path())
            {
                return Err(Objection::Stays(stays.why));
            }
        }
        Err(Objection::Updated)
    }
}

fn name_trace(trace: TraceKind, text: &str) -> Identifier {
    let text = text.to_string();
    match trace {
        TraceKind::BundleIdentifier => Identifier::BundleId(text),
        TraceKind::FlatpakData => Identifier::FlatpakId(text),
        TraceKind::SnapData => Identifier::SnapName(text),
        TraceKind::StoreData => Identifier::StoreFamily(text),
    }
}
