use std::path::Path;

use super::application_item::{identify_application, name_source};
use super::bundles::describe_bundle;
use super::computer::Computer;
use super::doubt::Doubt;
use super::shared::read_trace;
use super::{Leftover, LeftoverKind, Leftovers, Tie, WhenItGoes};
use crate::applications::{Application, Identifier};
use crate::model::{Item, Size, State, Tool};
use crate::platform::metadata;
use crate::providers::PATH;
use crate::providers::folder_reasons::{describe_reasons, identify};
use crate::sanitize::{clean_text, escape_text};

const KIND: &str = "Holds";
const TIE: &str = "Tied by";
const LABEL: &str = "Label";
const PROGRAM: &str = "Program";
const GOES_TOO: &str = "Goes too";
const LEFT_ALONE: &str = "Left alone";
const WAITS: &str = "its application cannot go";

pub(super) struct Beside {
    pub items: Vec<Item>,
    pub facts: Vec<(String, String)>,
}

impl Computer<'_> {
    pub(super) fn describe_what_is_left(&self, application: &Application, goes: bool) -> Beside {
        let mut owners = vec![application];
        if goes {
            owners.extend(self.list_others_that_may_go(application));
        }
        let mut leftovers = self.search.find_left_when_all_go(application, &owners);
        let facts = list_facts_of_the_application(&leftovers, goes);
        leftovers.found.retain(|found| !found.goes.is_certain());
        let mut listed = self.installed.applications.iter();
        let first = listed.find(|one| owners.contains(one));
        let is_the_first = first.is_none_or(|first| first == application);
        let offered = leftovers.found.into_iter();
        let offered = offered.filter(|found| goes && (is_the_first || found.tie == Tie::Program));
        Beside {
            items: offered
                .filter_map(|found| describe_leftover(&found, &owners))
                .collect(),
            facts,
        }
    }

    fn list_others_that_may_go(&self, application: &Application) -> Vec<&Application> {
        let has_the_same = |other: &&Application| {
            *other != application && find_shared_identifier(application, other)
        };
        let others = self.installed.applications.iter().filter(has_the_same);
        let others: Vec<&Application> = others.collect();
        let may_go = |other: &&Application| {
            let verdict = self.judge(other);
            verdict.is_some_and(|verdict| verdict.objection.is_none())
        };
        if others.iter().all(may_go) {
            others
        } else {
            Vec::new()
        }
    }
}

fn find_shared_identifier(application: &Application, other: &Application) -> bool {
    let own: Vec<_> = application
        .identifiers
        .iter()
        .filter_map(read_trace)
        .collect();
    let mut theirs = other.identifiers.iter().filter_map(read_trace);
    theirs.any(|(trace, text)| {
        let mut own = own.iter();
        own.any(|own| own.0 == trace && own.1.eq_ignore_ascii_case(text))
    })
}

fn describe_leftover(leftover: &Leftover, owners: &[&Application]) -> Option<Item> {
    let application = owners.first()?;
    let names: Vec<&str> = owners.iter().map(|owner| owner.name.as_str()).collect();
    let doubts = list_doubts(leftover, &names);
    let risks = doubts.iter().map(Doubt::find_risk);
    Some(Item {
        id: identify(&leftover.path),
        tool: Tool::Uninstall,
        group: name_source(application.source).to_string(),
        label: format!("{} of {}", name_kind(leftover.kind), names.join(" and ")),
        details: list_facts(leftover, application.identifiers.iter())?,
        reasons_not_ticked: describe_reasons(&doubts),
        risk: risks.max()?,
        target: describe_bundle(&leftover.path, metadata(&leftover.path).ok()?.identity),
        size: Size::Unknown,
        preselected: false,
        state: State::Available,
        last_used: None,
        blocked_by: owners
            .iter()
            .map(|owner| identify_application(owner))
            .collect::<Option<Vec<String>>>()?,
        stops_first: Vec::new(),
    })
}

pub(super) fn list_facts<'a>(
    leftover: &Leftover,
    mut identifiers: impl Iterator<Item = &'a Identifier>,
) -> Option<Vec<(String, String)>> {
    let tie = match leftover.tie {
        Tie::Identifier => {
            let (_, text) = identifiers.find_map(read_trace)?;
            format!("its identifier, {text}")
        }
        Tie::Program => "the program of the application that it starts".into(),
    };
    let agent = leftover.agent.iter().flat_map(|agent| {
        [
            (LABEL, escape_text(agent.label.as_ref())),
            (PROGRAM, escape_text(agent.program.as_os_str())),
        ]
    });
    let facts = [
        (PATH, clean_text(leftover.path.as_os_str())),
        (KIND, explain_kind(leftover.kind).into()),
        (TIE, tie),
    ];
    let facts = facts.into_iter().chain(agent);
    Some(
        facts
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
    )
}

fn list_doubts(leftover: &Leftover, owners: &[&str]) -> Vec<Doubt> {
    let bears_another_name = |agent: &super::ShownAgent| !agent.bears_the_identifier;
    let is_maybe_by_hand = leftover.agent.as_ref().is_some_and(bears_another_name);
    let caution = leftover.caution.map(Doubt::HasACaution);
    let is_shared = owners.len() > 1;
    [Doubt::IsLeftBehind]
        .into_iter()
        .chain((leftover.kind == LeftoverKind::Settings).then_some(Doubt::HoldsSettings))
        .chain((leftover.kind == LeftoverKind::Data).then_some(Doubt::MayBeUnique))
        .chain(is_maybe_by_hand.then_some(Doubt::MaybeWrittenByHand))
        .chain(is_shared.then(|| Doubt::WaitsForAll(list_names(owners))))
        .chain(caution)
        .collect()
}

fn list_names(owners: &[&str]) -> Vec<String> {
    owners.iter().map(|owner| (*owner).to_string()).collect()
}

fn list_facts_of_the_application(leftovers: &Leftovers, goes: bool) -> Vec<(String, String)> {
    let found = leftovers
        .found
        .iter()
        .map(|found| (&found.path, found.goes, WAITS));
    let refused = leftovers.left_alone.iter();
    let refused = refused.map(|place| (&place.path, place.goes, place.why.as_str()));
    let (mut too, mut alone) = (Vec::new(), Vec::new());
    for (path, when, why) in refused.chain(found.clone().filter(|_| !goes)) {
        let shown = clean_text(path.as_os_str());
        if goes && when.is_certain() {
            too.push(write_what_goes_too(path, when));
        } else {
            alone.push(format!("{shown} ({why})"));
        }
    }
    let certain = found.filter(|(_, when, _)| goes && when.is_certain());
    too.extend(certain.map(|(path, when, _)| write_what_goes_too(path, when)));
    let facts = [(GOES_TOO, too), (LEFT_ALONE, alone)];
    let facts = facts.into_iter().filter(|(_, places)| !places.is_empty());
    facts
        .map(|(name, places)| (name.to_string(), places.join("; ")))
        .collect()
}

fn write_what_goes_too(path: &Path, when: WhenItGoes) -> String {
    let shown = clean_text(path.as_os_str());
    match when {
        WhenItGoes::WithTheApplicationButASnapshotStays { days } => {
            format!("{shown}, of which snap keeps a copy for about {days} days")
        }
        WhenItGoes::WithTheApplication | WhenItGoes::OnlyWhenChosen => shown,
    }
}

fn name_kind(kind: LeftoverKind) -> &'static str {
    match kind {
        LeftoverKind::Cache => "Cache",
        LeftoverKind::Settings => "Settings",
        LeftoverKind::Data => "Data",
        LeftoverKind::Agent => "Background service",
    }
}

fn explain_kind(kind: LeftoverKind) -> &'static str {
    match kind {
        LeftoverKind::Cache => "a cache, which the application makes again",
        LeftoverKind::Settings => "its settings",
        LeftoverKind::Data => "its data, such as files and accounts",
        LeftoverKind::Agent => "the file that starts a part of it at each login",
    }
}
