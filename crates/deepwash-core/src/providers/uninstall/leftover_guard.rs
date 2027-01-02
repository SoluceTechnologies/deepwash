use std::collections::HashSet;
use std::path::PathBuf;

use super::Leftover;
use super::application_item::{START_OF_AN_APPLICATION, identify_application, name_source};
use super::bundles::describe_bundle;
use super::computer::Computer;
use super::leftover_items::list_facts;
use super::objection::Objection;
use crate::applications::{Application, Identifier, Source};
use crate::model::{Item, Plan};
use crate::platform::metadata;

const SOURCES_WITH_LEFTOVERS: [Source; 5] = [
    Source::Bundle,
    Source::Flatpak { user: false },
    Source::Flatpak { user: true },
    Source::Snap,
    Source::Store,
];

impl Computer<'_> {
    pub(super) fn check_leftover_again(&self, item: &Item) -> Result<(), Objection> {
        let is_awaited = |one: &&Application| {
            identify_application(one).is_some_and(|id| item.blocked_by.contains(&id))
        };
        if let Some(installed) = self.search.list_entries().find(is_awaited) {
            return Err(Objection::ApplicationStillThere(installed.name.clone()));
        }
        let path = item.find_path().ok_or(Objection::Updated)?;
        let gone = item.blocked_by.first().and_then(|id| read_back(id));
        let gone = gone.ok_or(Objection::Updated)?;
        let leftovers = self.search.find_left_by(&gone);
        let mut left_alone = leftovers.left_alone.iter();
        if let Some(refused) = left_alone.find(|place| path.starts_with(&place.path)) {
            return Err(Objection::Stays(refused.why.clone()));
        }
        let mut found = leftovers.found.iter();
        let found = found.find(|found| found.path == path);
        let found = found.ok_or(Objection::Updated)?;
        let identity = metadata(path).map_err(|_| Objection::Updated)?.identity;
        let is_the_same = list_facts(found, gone.identifiers.iter()).as_ref()
            == Some(&item.details)
            && describe_bundle(path, identity) == item.target;
        is_the_same.then_some(()).ok_or(Objection::Updated)
    }

    pub(super) fn list_what_was_not_shown(&self, plan: &Plan, gone: &[String]) -> Vec<PathBuf> {
        let entries = self.search.list_entries();
        let installed: HashSet<String> = entries.filter_map(identify_application).collect();
        let gone = gone.iter().filter(|id| !installed.contains(*id));
        let was_shown = |found: &Leftover| {
            let mut shown = plan.items.iter().chain(&plan.hidden);
            shown.any(|item| item.find_path() == Some(&found.path))
        };
        let mut places = Vec::new();
        for gone in gone.filter_map(|id| read_back(id)) {
            let found = self.search.find_left_by(&gone).found.into_iter();
            let is_tied = |found: &Leftover| {
                let agent = found.agent.as_ref();
                agent.is_none_or(|agent| agent.bears_the_identifier)
            };
            let found = found.filter(|found| is_tied(found) && !was_shown(found));
            places.extend(found.map(|found| found.path));
        }
        places.sort();
        places.dedup();
        places
    }
}

fn read_back(id: &str) -> Option<Application> {
    let (start, rest) = id.split_once(':')?;
    let (source, name) = rest.split_once(':')?;
    let mut sources = SOURCES_WITH_LEFTOVERS.into_iter();
    let source = sources.find(|known| name_source(*known) == source)?;
    let name = name.split('@').next()?;
    let identifier = match source {
        Source::Bundle => Identifier::BundleId(name.into()),
        Source::Flatpak { .. } => Identifier::FlatpakId(name.split('/').next()?.into()),
        Source::Snap => Identifier::SnapName(name.into()),
        Source::Store => Identifier::StoreFamily(name.into()),
        _ => return None,
    };
    let is_known = start == START_OF_AN_APPLICATION && identifier.is_well_formed();
    is_known.then(|| Application {
        identifiers: vec![identifier],
        ..Application::new(source, name.into())
    })
}
