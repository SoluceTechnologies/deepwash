use deepwash_core::model::{CancelToken, Tool};
use deepwash_core::providers::docker::Engine;

use super::docker::open_engine_search;
use super::purge::open_project_search;
use crate::cli::{DockerArgs, ItemChoice, PurgeArgs};
use crate::exit::Failure;
use crate::run::{Findings, Observer, Work, find_items};

#[derive(Default)]
pub struct SearchArguments {
    pub docker: DockerArgs,
    pub purge: PurgeArgs,
}

impl SearchArguments {
    pub fn find_choice(&self, tool: Tool) -> &ItemChoice {
        match tool {
            Tool::Docker => &self.docker.choice,
            _ => &self.purge.choice,
        }
    }

    pub fn search(
        &self,
        tool: Tool,
        choice: &ItemChoice,
        observer: &mut dyn Observer,
        cancel: &CancelToken,
    ) -> Result<(Vec<Engine>, Findings), Failure> {
        let filters = self.find_choice(tool).read_filters();
        if tool == Tool::Docker {
            let (session, search) = open_engine_search(&self.docker)?;
            let work = Work::Engines(search);
            return find_items(&work, &session, (choice, filters), observer, cancel);
        }
        let (session, search) = open_project_search(&self.purge, cancel)?;
        let work = search.describe_work();
        find_items(&work, &session, (choice, filters), observer, cancel)
    }
}
