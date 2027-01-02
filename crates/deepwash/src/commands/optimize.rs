use std::sync::Arc;

use deepwash_core::config::Config;
use deepwash_core::exec::OwnerTools;
use deepwash_core::model::{CancelToken, Filters};
use deepwash_core::platform::{is_elevated_by_sudo, is_root_user};
use deepwash_core::providers::{Upkeep, UpkeepGuard};
use deepwash_core::safety::Guard;

use super::rights::warn_about_administrator;
use crate::cli::{Global, OptimizeArgs};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::run::{Agreement, Job, MakeGuard, Work, run_headless};
use crate::session::Session;

const NOT_WITH_SUDO: &str = "'optimize' does not run with sudo, because some of its tasks are about your own account. It lets sudo ask for your password when a selected task needs that. Run the same command without sudo";

pub struct UpkeepSearch {
    provider: Upkeep,
    guard: UpkeepGuard,
}

pub fn optimize(
    arguments: &OptimizeArgs,
    global: &Global,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    let (session, search) = open_upkeep_search(cancel)?;
    let job = Job {
        command: "optimize",
        work: search.describe_work(),
        agreement: Agreement::ask_unless(global.yes),
        cancel,
        choice: &arguments.read_choice(),
        filters: Filters::default(),
        searches_a_given_path: false,
    };
    Ok(run_headless(&job, &session, global, console))
}

pub fn open_upkeep_search(cancel: &CancelToken) -> Result<(Session, UpkeepSearch), Failure> {
    if is_elevated_by_sudo() {
        return Err(Failure::refused(NOT_WITH_SUDO).say_in_short("not with sudo"));
    }
    let mut session = Session::open()?;
    let warning = warn_about_administrator(is_root_user());
    session.warnings.extend(warning.map(str::to_string));
    let tools = OwnerTools::of_this_computer();
    let search = UpkeepSearch {
        provider: Upkeep {
            dirs: session.dirs.clone(),
            tools: tools.clone(),
        },
        guard: UpkeepGuard {
            dirs: session.dirs.clone(),
            tools,
            cancel: cancel.clone(),
        },
    };
    Ok((session, search))
}

impl UpkeepSearch {
    pub fn describe_work(&self) -> Work<'_> {
        Work::Folders {
            provider: &self.provider,
            guards: &self.guard,
        }
    }
}

impl MakeGuard for UpkeepGuard {
    fn make_guard(&self, _config: &Config) -> Arc<dyn Guard> {
        Arc::new(self.clone())
    }
}
