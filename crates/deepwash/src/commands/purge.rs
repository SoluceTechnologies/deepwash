use std::path::PathBuf;
use std::sync::Arc;

use deepwash_core::model::{CancelToken, Filters};
use deepwash_core::platform::{Mounts, is_elevated_by_sudo, is_root_user};
use deepwash_core::providers::{ProjectGuard, Projects, default_roots};
use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::Walker;

use super::rights::{refuse_sudo, warn_about_administrator};
use crate::cli::{Global, PurgeArgs};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::run::{Agreement, Job, Work, run_headless};
use crate::session::Session;

pub fn purge(
    arguments: &PurgeArgs,
    global: &Global,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    refuse_sudo(is_elevated_by_sudo())?;
    let mut session = Session::open()?;
    let warning = warn_about_administrator(is_root_user());
    session.loaded.warnings.extend(warning.map(str::to_string));
    let roots = choose_roots(arguments, &mut session)?;
    for root in &roots {
        console.detail(&format!("scans {}", root.display()));
    }
    let walker = start_walker(session.loaded.config.threads)?;
    let provider = Projects {
        roots,
        extra_names: arguments.name.clone(),
        config: session.loaded.config.clone(),
        home: session.dirs.home.clone(),
        walker: Arc::clone(&walker),
    };
    let filters = Filters {
        min_size: arguments.choice.min_size,
        older_than: arguments.choice.older_than,
    };
    let guard = ProjectGuard {
        extra_names: arguments.name.clone(),
        recent_days: session.loaded.config.recent_days,
        filters,
        walker,
        cancel: cancel.clone(),
    };
    let job = Job {
        command: "purge",
        work: Work::Folders {
            provider: &provider,
            guard: Arc::new(guard),
        },
        agreement: Agreement::ask_unless(global.yes),
        cancel,
        choice: &arguments.choice,
        filters,
    };
    Ok(run_headless(&job, &session, global, console))
}

fn choose_roots(arguments: &PurgeArgs, session: &mut Session) -> Result<Vec<PathBuf>, Failure> {
    if let Some(path) = &arguments.path {
        if path.is_dir() {
            return Ok(vec![path.clone()]);
        }
        let path = clean_text(path.as_os_str());
        return Err(Failure::usage(format!(
            "'{path}' is not a folder that can be read. Give the folder that holds your projects"
        )));
    }
    let configured = &session.loaded.config.purge_paths;
    if !configured.is_empty() {
        return Ok(configured.clone());
    }
    let roots = default_roots(&session.dirs);
    if roots.is_empty() {
        session.loaded.warnings.push(
            "no project folder was found in your home folder. Give one, such as 'deepwash purge PATH'".into(),
        );
    }
    Ok(roots)
}

fn start_walker(threads: Option<usize>) -> Result<Arc<Walker>, Failure> {
    let fail = |message: String| Failure::new(Exit::SomeFailed, message);
    let mounts = Mounts::load().map_err(|error| {
        fail(format!(
            "the mounted filesystems cannot be listed: {error}. Try again"
        ))
    })?;
    let walker = Walker::new(threads, Arc::new(mounts)).map_err(|error| fail(error.to_string()))?;
    Ok(Arc::new(walker))
}
