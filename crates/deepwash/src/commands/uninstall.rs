use std::sync::Arc;

use deepwash_core::config::Config;
use deepwash_core::exec::OwnerTools;
use deepwash_core::model::{CancelToken, Filters};
use deepwash_core::platform::{is_elevated_by_sudo, is_root_user};
use deepwash_core::providers::uninstall::{Uninstall, UninstallGuard};
use deepwash_core::safety::Guard;

use super::rights::warn_about_administrator;
use super::walker::start_walker;
use crate::cli::{Global, UninstallArgs};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::run::{Agreement, Job, MakeGuard, Work, run_headless};
use crate::session::Session;

const NOT_WITH_SUDO: &str = "'uninstall' does not run with sudo, because administrator rights would hide your own applications and let it remove the files of others. Run the same command without sudo: it asks for the password itself, and only for what needs it";

pub struct ApplicationSearch {
    pub provider: Uninstall,
    pub guard: UninstallGuard,
}

pub fn uninstall(
    arguments: &UninstallArgs,
    global: &Global,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    let is_somebody_there = console.read_answer.is_some();
    let (session, search) = open_application_search(is_somebody_there, cancel)?;
    let job = Job {
        command: "uninstall",
        work: search.describe_work(),
        agreement: Agreement::ask_unless(global.yes),
        cancel,
        choice: &arguments.read_choice(),
        filters: Filters::default(),
        searches_a_given_path: false,
    };
    Ok(run_headless(&job, &session, global, console))
}

pub fn open_application_search(
    is_somebody_there: bool,
    cancel: &CancelToken,
) -> Result<(Session, ApplicationSearch), Failure> {
    refuse_sudo_for_applications(is_elevated_by_sudo())?;
    let mut session = Session::open()?;
    let warning = warn_about_administrator(is_root_user());
    session.warnings.extend(warning.map(str::to_string));
    let walker = start_walker(session.loaded.config.threads)?;
    let mut tools = OwnerTools::of_this_computer();
    if !is_somebody_there {
        tools.expect_nobody();
    }
    let provider = Uninstall {
        dirs: session.dirs.clone(),
        walker: Arc::clone(&walker),
        tools: tools.clone(),
    };
    let guard = UninstallGuard {
        dirs: session.dirs.clone(),
        walker,
        tools,
        cancel: cancel.clone(),
    };
    Ok((session, ApplicationSearch { provider, guard }))
}

fn refuse_sudo_for_applications(is_elevated_by_sudo: bool) -> Result<(), Failure> {
    if is_elevated_by_sudo {
        return Err(Failure::refused(NOT_WITH_SUDO).say_in_short("not with sudo"));
    }
    Ok(())
}

impl ApplicationSearch {
    pub fn describe_work(&self) -> Work<'_> {
        Work::Folders {
            provider: &self.provider,
            guards: &self.guard,
        }
    }
}

impl MakeGuard for UninstallGuard {
    fn make_guard(&self, _config: &Config) -> Arc<dyn Guard> {
        Arc::new(self.clone())
    }
}
