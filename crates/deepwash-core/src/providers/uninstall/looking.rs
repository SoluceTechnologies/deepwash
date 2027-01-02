use std::path::{Path, PathBuf};

use super::findings::Findings;
use super::neighbours::{Neighbours, bears_identifier};
use super::places::{HOME, LOCAL_DATA_OF_WINDOWS, Place, WrittenPlace};
use super::shared::Claim;
use super::{LeftAlone, Leftover, Search, ShownAgent};
use crate::applications::{Application, find_agents};
use crate::platform::normalize_for_comparison;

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
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(problem) => return findings.mention(problem),
        };
        let objection = claim.find_objection(place.kind).map(str::to_string);
        let objection = objection
            .or_else(|| self.find_application_inside(&path))
            .or_else(|| self.protection.find_refusal(&path));
        match objection {
            Some(why) => findings.refuse(LeftAlone::new(&path, why)),
            None => findings.offer(Leftover {
                path,
                kind: place.kind,
                tie: place.tie,
                goes: place.goes,
                agent,
            }),
        }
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
        let agents = match find_agents(&self.disk.mounts, &folder, bundle) {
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

    pub(super) fn locate(&self, place: &WrittenPlace) -> Result<Option<PathBuf>, LeftAlone> {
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
        let path = normalize_for_comparison(path);
        let mut applications = self.places_of_applications.iter();
        let (_, name) = applications.find(|(place, _)| place.starts_with(&path))?;
        Some(format!("'{name}' is installed there"))
    }
}
