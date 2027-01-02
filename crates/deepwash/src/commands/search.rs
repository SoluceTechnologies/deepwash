use deepwash_core::model::{CancelToken, Filters, Tool};
use deepwash_core::providers::docker::Engine;

use super::clean::open_cache_search;
use super::docker::open_engine_search;
use super::installer::open_installer_search;
use super::purge::open_project_search;
use crate::cli::{CleanArgs, DockerArgs, InstallerArgs, ItemChoice, PurgeArgs};
use crate::exit::Failure;
use crate::run::{Findings, Observer, Work, find_items};
use crate::session::Session;

#[derive(Default)]
pub struct SearchArguments {
    pub clean: CleanArgs,
    pub docker: DockerArgs,
    pub installer: InstallerArgs,
    pub purge: PurgeArgs,
}

impl SearchArguments {
    pub fn find_choice(&self, tool: Tool) -> Option<&ItemChoice> {
        match tool {
            Tool::Clean => Some(&self.clean.choice),
            Tool::Docker => Some(&self.docker.choice),
            Tool::Purge => Some(&self.purge.choice),
            Tool::Installer => Some(&self.installer.choice),
            Tool::Analyze | Tool::Uninstall => None,
        }
    }

    pub fn search(
        &self,
        tool: Tool,
        choice: &ItemChoice,
        observer: &mut dyn Observer,
        cancel: &CancelToken,
    ) -> Result<(Vec<Engine>, Findings), Failure> {
        let filters = self.find_choice(tool).map(ItemChoice::read_filters);
        let filters: Filters = filters.unwrap_or_default();
        self.open(tool, cancel, |session, work| {
            find_items(work, session, (choice, filters), observer, cancel)
        })?
    }

    pub fn open<Outcome>(
        &self,
        tool: Tool,
        cancel: &CancelToken,
        act: impl FnOnce(&Session, &Work) -> Outcome,
    ) -> Result<Outcome, Failure> {
        match tool {
            Tool::Clean => {
                let (session, search) = open_cache_search(&self.clean, cancel)?;
                Ok(act(&session, &search.describe_work()))
            }
            Tool::Docker => {
                let (session, search) = open_engine_search(&self.docker)?;
                Ok(act(&session, &Work::Engines(search)))
            }
            Tool::Purge => {
                let (session, search) = open_project_search(&self.purge, cancel)?;
                Ok(act(&session, &search.describe_work()))
            }
            Tool::Installer => {
                let (session, search) = open_installer_search(&self.installer, cancel)?;
                Ok(act(&session, &search.describe_work()))
            }
            Tool::Analyze => Err(Failure::refused(
                "'analyze' finds nothing to remove by itself. Run 'deepwash analyze' to see where the space of a folder goes",
            )),
            Tool::Uninstall => Err(Failure::refused(format!(
                "this version of Deepwash has no '{}' yet. 'deepwash --help' lists what it can do",
                tool.name()
            ))),
        }
    }
}
