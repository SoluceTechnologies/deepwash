use deepwash_core::model::{CancelToken, Tool};
use deepwash_core::providers::docker::Engine;

use super::clean::open_cache_search;
use super::docker::open_engine_search;
use super::installer::open_installer_search;
use super::optimize::open_upkeep_search;
use super::purge::open_project_search;
use super::uninstall::open_application_search;
use crate::cli::{
    CleanArgs, DockerArgs, InstallerArgs, ItemChoice, OptimizeArgs, PurgeArgs, UninstallArgs,
};
use crate::exit::Failure;
use crate::run::{Findings, Observer, Work, find_items};
use crate::session::Session;

#[derive(Default)]
pub struct SearchArguments {
    pub clean: CleanArgs,
    pub docker: DockerArgs,
    pub installer: InstallerArgs,
    pub purge: PurgeArgs,
    pub uninstall: UninstallArgs,
    pub optimize: OptimizeArgs,
}

impl SearchArguments {
    pub fn read_choice(&self, tool: Tool) -> ItemChoice {
        match tool {
            Tool::Clean => self.clean.choice.clone(),
            Tool::Docker => self.docker.choice.clone(),
            Tool::Purge => self.purge.choice.clone(),
            Tool::Installer => self.installer.choice.clone(),
            Tool::Uninstall => self.uninstall.read_choice(),
            Tool::Optimize => self.optimize.read_choice(),
            Tool::Analyze => ItemChoice::default(),
        }
    }

    pub fn search(
        &self,
        tool: Tool,
        choice: &ItemChoice,
        observer: &mut dyn Observer,
        cancel: &CancelToken,
    ) -> Result<(Vec<Engine>, Findings), Failure> {
        let filters = self.read_choice(tool).read_filters();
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
            Tool::Optimize => {
                let (session, search) = open_upkeep_search(cancel)?;
                Ok(act(&session, &search.describe_work()))
            }
            Tool::Installer => {
                let (session, search) = open_installer_search(&self.installer, cancel)?;
                Ok(act(&session, &search.describe_work()))
            }
            Tool::Analyze => Err(Failure::refused(
                "'analyze' finds nothing to remove by itself. Run 'deepwash analyze' to see where the space of a folder goes",
            )),
            Tool::Uninstall => {
                let (session, search) = open_application_search(true, cancel)?;
                Ok(act(&session, &search.describe_work()))
            }
        }
    }
}
