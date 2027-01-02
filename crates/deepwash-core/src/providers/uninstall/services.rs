use std::path::{Path, PathBuf};

use super::computer::Computer;
use super::doubt::Doubt;
use super::{Leftover, ShownAgent};
use crate::applications::{Application, find_agents, is_service_label, list_labels};
use crate::exec::Wanted;
use crate::model::{Item, OwnerCommand, Risk, Size, State, Tool};
use crate::platform::find_account_number;
use crate::providers::folder_reasons::describe_reasons;
use crate::sanitize::clean_text;

const START_OF_A_SERVICE: &str = "service";
const AGENTS: [&str; 2] = ["Library", "LaunchAgents"];
const DAEMONS: &str = "LaunchDaemons";
const WRITTEN_IN: &str = "Written in";
const PROGRAM: &str = "Program";

pub(super) struct Service {
    pub item: Item,
    pub program: PathBuf,
}

impl Computer<'_> {
    pub(super) fn find_services_to_stop(&self, bundle: &Application, group: &str) -> Vec<Service> {
        let leftovers = self.search.find_left_by(bundle).found.into_iter();
        let agents = leftovers.filter_map(|Leftover { path, agent, .. }| Some((path, agent?)));
        let agents: Vec<(PathBuf, ShownAgent)> = agents.collect();
        if agents.is_empty() {
            return Vec::new();
        }
        let Some(labels) = self.list_labels_of_agents() else {
            return Vec::new();
        };
        let is_named_once = |label: &str| labels.iter().filter(|one| *one == label).count() == 1;
        let agents = agents
            .into_iter()
            .filter(|(_, agent)| is_service_label(&agent.label) && is_named_once(&agent.label));
        agents
            .filter_map(|(file, agent)| self.describe_service(bundle, group, &file, agent))
            .collect()
    }

    pub(super) fn list_files_that_start_it(&self, bundle: &Path) -> Vec<String> {
        let local = &self.search.disk.local;
        let (home, root) = (&self.search.home, &self.search.root);
        let folders = [(home, AGENTS[1]), (root, AGENTS[1]), (root, DAEMONS)];
        let folders = folders.map(|(start, name)| start.join(AGENTS[0]).join(name));
        let found = folders.iter().flat_map(|folder| {
            let agents = find_agents(local, folder, bundle).unwrap_or_default();
            agents
                .into_iter()
                .map(|agent| clean_text(folder.join(agent.file).as_os_str()))
        });
        found.collect()
    }

    fn list_labels_of_agents(&self) -> Option<Vec<String>> {
        let local = &self.search.disk.local;
        let mut labels = Vec::new();
        for start in [&self.search.home, &self.search.root] {
            let folder = start.join(AGENTS[0]).join(AGENTS[1]);
            if folder.symlink_metadata().is_ok() {
                labels.extend(list_labels(local, &folder).ok()?);
            }
        }
        Some(labels)
    }

    fn describe_service(
        &self,
        bundle: &Application,
        group: &str,
        file: &Path,
        agent: ShownAgent,
    ) -> Option<Service> {
        let ShownAgent { label, program, .. } = agent;
        let (file, started) = (file.to_str()?, program.to_str()?);
        let wanted = Wanted {
            name: format!("gui/{}/{label}", find_account_number()?),
            installation: None,
            what_is_known: Some(format!("{file}\n{started}")),
        };
        let command = (OwnerCommand::LaunchctlBootout, self.system);
        let offer = self.offer(command, &wanted).ok()?;
        let details = [(WRITTEN_IN, file), (PROGRAM, started)];
        let item = Item {
            id: format!("{START_OF_A_SERVICE}:{label}"),
            tool: Tool::Uninstall,
            group: group.to_string(),
            label: format!("{label}, which {} starts in the background", bundle.name),
            details: details
                .map(|(key, value)| (key.to_string(), clean_text(value.as_ref())))
                .into(),
            reasons_not_ticked: describe_reasons(&[Doubt::StopsWithItsApplication]),
            target: offer.target,
            size: Size::Exact(0),
            risk: Risk::Costly,
            preselected: false,
            state: State::Available,
            last_used: None,
            blocked_by: Vec::new(),
            stops_first: Vec::new(),
        };
        Some(Service { item, program })
    }
}
