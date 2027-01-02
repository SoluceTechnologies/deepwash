use std::sync::Arc;

use deepwash_core::config::Config;
use deepwash_core::model::{CancelToken, Filters};
use deepwash_core::platform::{is_elevated_by_sudo, is_root_user};
use deepwash_core::providers::{CacheGuard, Caches};
use deepwash_core::safety::Guard;

use super::rights::{refuse_sudo, warn_about_administrator};
use super::rules::load_rules;
use super::walker::start_walker;
use crate::cli::{CleanArgs, Global};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::run::{Agreement, Job, MakeGuard, Work, run_headless};
use crate::session::Session;

pub struct CacheSearch {
    pub provider: Caches,
    pub guard: CacheGuard,
    pub filters: Filters,
}

pub fn clean(
    arguments: &CleanArgs,
    global: &Global,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    let (session, search) = open_cache_search(arguments, cancel)?;
    let job = Job {
        command: "clean",
        work: search.describe_work(),
        agreement: Agreement::ask_unless(global.yes),
        cancel,
        choice: &arguments.choice,
        filters: search.filters,
        searches_a_given_path: false,
    };
    Ok(run_headless(&job, &session, global, console))
}

pub fn open_cache_search(
    arguments: &CleanArgs,
    cancel: &CancelToken,
) -> Result<(Session, CacheSearch), Failure> {
    refuse_sudo("clean", "caches", is_elevated_by_sudo())?;
    let mut session = Session::open()?;
    let warning = warn_about_administrator(is_root_user());
    session.warnings.extend(warning.map(str::to_string));
    let rules = load_rules()?;
    let walker = start_walker(session.loaded.config.threads)?;
    let filters = arguments.choice.read_filters();
    let provider = Caches {
        rules,
        dirs: session.dirs.clone(),
        walker: Arc::clone(&walker),
    };
    let guard = CacheGuard {
        rules,
        dirs: session.dirs.clone(),
        filters,
        walker,
        cancel: cancel.clone(),
    };
    let search = CacheSearch {
        provider,
        guard,
        filters,
    };
    Ok((session, search))
}

impl CacheSearch {
    pub fn describe_work(&self) -> Work<'_> {
        Work::Folders {
            provider: &self.provider,
            guards: &self.guard,
        }
    }
}

impl MakeGuard for CacheGuard {
    fn make_guard(&self, _config: &Config) -> Arc<dyn Guard> {
        Arc::new(self.clone())
    }
}
