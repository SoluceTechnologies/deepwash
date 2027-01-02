use std::env;
use std::sync::Arc;

use deepwash_core::config::Config;
use deepwash_core::model::{CancelToken, Filters};
use deepwash_core::platform::{is_elevated_by_sudo, is_root_user};
use deepwash_core::providers::{InstallerGuard, Installers, LEAST_AGE_DAYS, list_download_folders};
use deepwash_core::safety::Guard;

use super::rights::{refuse_sudo, warn_about_administrator};
use super::walker::start_walker;
use crate::cli::{Global, InstallerArgs};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::run::{Agreement, Job, MakeGuard, Work, run_headless};
use crate::session::Session;

const TAKES_NEW_ONES: &str = "DEEPWASH_TEST_NEW_INSTALLERS";

pub struct InstallerSearch {
    pub provider: Installers,
    pub guard: InstallerGuard,
    pub filters: Filters,
}

pub fn installer(
    arguments: &InstallerArgs,
    global: &Global,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    let (session, search) = open_installer_search(arguments, cancel)?;
    for folder in &search.provider.folders {
        console.detail(&format!("looks into {}", folder.display()));
    }
    let job = Job {
        command: "installer",
        work: search.describe_work(),
        agreement: Agreement::ask_unless(global.yes),
        cancel,
        choice: &arguments.choice,
        filters: search.filters,
        searches_a_given_path: false,
    };
    Ok(run_headless(&job, &session, global, console))
}

pub fn open_installer_search(
    arguments: &InstallerArgs,
    cancel: &CancelToken,
) -> Result<(Session, InstallerSearch), Failure> {
    refuse_sudo("installer", "downloads", is_elevated_by_sudo())?;
    let mut session = Session::open()?;
    let warning = warn_about_administrator(is_root_user());
    session.warnings.extend(warning.map(str::to_string));
    let walker = start_walker(session.loaded.config.threads)?;
    let folders = list_download_folders(&session.dirs);
    let least_age_days = choose_least_age();
    let filters = arguments.choice.read_filters();
    let provider = Installers {
        folders: folders.clone(),
        dirs: session.dirs.clone(),
        walker: Arc::clone(&walker),
        is_permanent: arguments.permanent,
        least_age_days,
    };
    let guard = InstallerGuard {
        folders,
        dirs: session.dirs.clone(),
        walker,
        is_permanent: arguments.permanent,
        least_age_days,
        filters,
        cancel: cancel.clone(),
    };
    let search = InstallerSearch {
        provider,
        guard,
        filters,
    };
    Ok((session, search))
}

fn choose_least_age() -> u32 {
    let takes_new_ones = cfg!(debug_assertions) && env::var_os(TAKES_NEW_ONES).is_some();
    if takes_new_ones { 0 } else { LEAST_AGE_DAYS }
}

impl InstallerSearch {
    pub fn describe_work(&self) -> Work<'_> {
        Work::Folders {
            provider: &self.provider,
            guards: &self.guard,
        }
    }
}

impl MakeGuard for InstallerGuard {
    fn make_guard(&self, _config: &Config) -> Arc<dyn Guard> {
        Arc::new(self.clone())
    }
}
