use std::path::{Path, PathBuf};

use super::disk::{Entry, NEEDS_PERMISSION};
use super::findings::Findings;
use super::neighbours::{Neighbours, bears_identifier};
use super::places::{HOME, LOCAL_DATA_OF_WINDOWS, Place, ROOT, WrittenPlace};
use super::shared::Claim;
use super::{LeftAlone, Leftover, LeftoverKind, Search, ShownAgent};
use crate::applications::{Application, TraceKind, find_agents, find_agents_without_their_program};
use crate::platform::Kind;
use crate::providers::privacy_of_macos::FOLDERS_OF_OTHER_APPLICATIONS;

const LINK_THAT_GOES: &str =
    "it is a link, and nobody can tell what its own uninstaller does with the place behind it";
const NO_LOCAL_DATA: &str = "the folder of the data of applications is not known, because the variable LOCALAPPDATA is not a full path";
const EVERY_ACCOUNT: &str = "snap deletes this data of every account of this computer";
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
        if written.start == ROOT {
            return self.look_at_system_data(place, &written, claim, findings);
        }
        let Entry { path, kind } = match self.locate(&written) {
            Ok(Some(entry)) => entry,
            Ok(None) => return,
            Err(problem) => {
                return findings.mention(problem.of_a_place_not_seen(place.goes));
            }
        };
        let is_a_link_that_goes = kind == Kind::Symlink && place.goes.is_certain();
        let obstacle = is_a_link_that_goes.then(|| LINK_THAT_GOES.to_string());
        let obstacle = obstacle.or_else(|| self.find_obstacle(&path));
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
                is_outside_the_home: false,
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
        let Some(written) = place.write("") else {
            return;
        };
        let folder = match self.disk.enter(&self.home, &written.folders) {
            Ok(Some(folder)) => folder,
            Ok(None) => return,
            Err(problem) => return findings.mention(problem),
        };
        let local = &self.disk.local;
        let agents = match application.place.as_deref() {
            Some(bundle) => find_agents(local, &folder, bundle),
            None => find_agents_without_their_program(local, &folder),
        };
        let agents = match agents {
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
        match self.find_folder_of(place)? {
            Some(folder) => self.disk.find(&folder, &place.name),
            None => Ok(None),
        }
    }

    pub(super) fn find_folder_of(
        &self,
        place: &WrittenPlace,
    ) -> Result<Option<PathBuf>, LeftAlone> {
        let start = match place.start {
            HOME => self.home.clone(),
            LOCAL_DATA_OF_WINDOWS => match &self.local_data {
                Some(folder) => self.disk.resolve(folder)?,
                None => return Err(LeftAlone::new(&self.home, NO_LOCAL_DATA)),
            },
            _ => return Ok(None),
        };
        self.enter(&start, &place.folders)
    }

    pub(super) fn enter(
        &self,
        start: &Path,
        names: &[String],
    ) -> Result<Option<PathBuf>, LeftAlone> {
        let is_of_another_application = FOLDERS_OF_OTHER_APPLICATIONS.iter().any(|folder| {
            let wanted = folder.split('/');
            wanted.eq(names.iter().take(2).map(String::as_str))
        });
        if self.hides_other_applications && is_of_another_application {
            let folder = names.iter().take(2);
            let folder = folder.fold(start.to_path_buf(), |way, name| way.join(name));
            return Err(LeftAlone::new(&folder, NEEDS_PERMISSION));
        }
        self.disk.enter(start, names)
    }

    fn find_application_inside(&self, path: &Path) -> Option<String> {
        let spellings = self.disk.list_spellings_of_an_entry(path);
        let found = self.list_applications_below(&spellings).next()?;
        let name = &found.application.name;
        Some(format!("'{name}' is installed there"))
    }
}

pub(super) fn find_caution(place: &Place) -> Option<&'static str> {
    let may_be_unique = matches!(place.kind, LeftoverKind::Settings | LeftoverKind::Data);
    match place.trace {
        TraceKind::SnapData => Some(EVERY_ACCOUNT),
        TraceKind::BundleIdentifier if may_be_unique => Some(ANOTHER_COPY),
        _ => None,
    }
}
