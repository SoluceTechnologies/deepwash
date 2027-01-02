use std::path::Path;

use super::disk::Entry;
use super::findings::Findings;
use super::neighbours::{Neighbours, bears_identifier};
use super::places::{HOME, LOCAL_DATA_OF_WINDOWS, Place, WrittenPlace};
use super::shared::Claim;
use super::{LeftAlone, Leftover, LeftoverKind, Search, ShownAgent};
use crate::applications::{Application, TraceKind, find_agents};

const ANOTHER_COPY: &str =
    "another copy of this application, outside your Applications folders, would lose it too";

impl Search<'_> {
    pub(super) fn look_at(
        &self,
        place: &Place,
        text: &str,
        agent: Option<ShownAgent>,
        claim: &Claim,
        findings: &mut Findings,
    ) {
        let Some(written) = place.write(text) else {
            return;
        };
        let path = match self.locate(&written) {
            Ok(Some(entry)) => entry.path,
            Ok(None) => return,
            Err(problem) => {
                return findings.mention(problem.of_a_place_not_seen(place.goes));
            }
        };
        let obstacle = self.find_obstacle(&path);
        let must_stay = obstacle.is_some();
        let objection = claim.find_objection(place.kind).map(str::to_string);
        match obstacle.or(objection) {
            Some(why) => findings.refuse(LeftAlone {
                goes: place.goes,
                must_stay,
                ..LeftAlone::new(&path, why)
            }),
            None => findings.offer(Leftover {
                path,
                kind: place.kind,
                tie: place.tie,
                goes: place.goes,
                caution: find_caution(place),
                agent,
            }),
        }
    }

    pub(super) fn find_obstacle(&self, path: &Path) -> Option<String> {
        let application = self.find_application_inside(path);
        application.or_else(|| self.protection.find_refusal(path))
    }

    pub(super) fn look_at_agents(
        &self,
        place: &Place,
        application: &Application,
        neighbours: &Neighbours,
        claim: &Claim,
        findings: &mut Findings,
    ) {
        let (Some(written), Some(bundle)) = (place.write(""), application.place.as_deref()) else {
            return;
        };
        let folder = match self.disk.enter(&self.home, &written.folders) {
            Ok(Some(folder)) => folder,
            Ok(None) => return,
            Err(problem) => return findings.mention(problem),
        };
        let agents = match find_agents(&self.disk.local, &folder, bundle) {
            Ok(agents) => agents,
            Err(why) => return findings.mention(LeftAlone::new(&folder, why)),
        };
        for agent in agents {
            let stem = agent.file.trim_end_matches(".plist");
            let owner = neighbours.find_owner_of_agent([&agent.label, stem]);
            let claim = owner.map_or_else(
                || claim.clone(),
                |owner| {
                    let name = &owner.name;
                    Claim::Refused(format!("its name says that it belongs to '{name}'"))
                },
            );
            let shown = ShownAgent {
                bears_the_identifier: bears_identifier(application, &agent.label),
                label: agent.label,
                program: agent.program,
            };
            self.look_at(place, &agent.file, Some(shown), &claim, findings);
        }
    }

    pub(super) fn locate(&self, place: &WrittenPlace) -> Result<Option<Entry>, LeftAlone> {
        let start = match place.start {
            HOME => self.home.clone(),
            LOCAL_DATA_OF_WINDOWS => match &self.local_data {
                Some(folder) => self.disk.resolve(folder)?,
                None => return Ok(None),
            },
            _ => return Ok(None),
        };
        match self.disk.enter(&start, &place.folders)? {
            Some(folder) => self.disk.find(&folder, &place.name),
            None => Ok(None),
        }
    }

    fn find_application_inside(&self, path: &Path) -> Option<String> {
        let spellings = self.disk.list_spellings_of_an_entry(path);
        let mut applications = self.places_of_applications.iter();
        let (_, name) = applications.find(|(place, _)| {
            let mut spellings = spellings.iter();
            spellings.any(|spelling| place.starts_with(spelling))
        })?;
        Some(format!("'{name}' is installed there"))
    }
}

fn find_caution(place: &Place) -> Option<&'static str> {
    let is_of_a_bundle = place.trace == TraceKind::BundleIdentifier;
    let may_be_unique = matches!(place.kind, LeftoverKind::Settings | LeftoverKind::Data);
    (is_of_a_bundle && may_be_unique).then_some(ANOTHER_COPY)
}
