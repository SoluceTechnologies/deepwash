use std::path::PathBuf;
use std::sync::Arc;

use deepwash_core::config::Config;
use deepwash_core::model::{CancelToken, Filters};
use deepwash_core::platform::{Mounts, is_elevated_by_sudo, is_root_user};
use deepwash_core::providers::{DefaultRoots, ProjectGuard, Projects, find_default_roots};
use deepwash_core::safety::Guard;
use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::Walker;

use super::rights::{refuse_sudo, warn_about_administrator};
use crate::cli::{Global, PurgeArgs};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::run::{Agreement, Job, MakeGuard, Work, run_headless};
use crate::session::Session;

pub struct ProjectSearch {
    pub provider: Projects,
    pub guard: ProjectGuard,
    pub filters: Filters,
}

pub fn purge(
    arguments: &PurgeArgs,
    global: &Global,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    let (session, search) = open_project_search(arguments, cancel)?;
    for root in &search.provider.roots {
        console.detail(&format!("scans {}", root.display()));
    }
    let job = Job {
        command: "purge",
        work: search.describe_work(),
        agreement: Agreement::ask_unless(global.yes),
        cancel,
        choice: &arguments.choice,
        filters: search.filters,
        searches_a_given_path: arguments.path.is_some(),
    };
    Ok(run_headless(&job, &session, global, console))
}

pub fn open_project_search(
    arguments: &PurgeArgs,
    cancel: &CancelToken,
) -> Result<(Session, ProjectSearch), Failure> {
    refuse_sudo(is_elevated_by_sudo())?;
    let mut session = Session::open()?;
    let warning = warn_about_administrator(is_root_user());
    session.warnings.extend(warning.map(str::to_string));
    let walker = start_walker(session.loaded.config.threads)?;
    let roots = choose_roots(arguments, &mut session, &walker)?;
    let provider = Projects {
        roots: roots.folders,
        mounts_left_out: roots.mounts_left_out,
        extra_names: arguments.name.clone(),
        config: session.loaded.config.clone(),
        home: session.dirs.home.clone(),
        walker: Arc::clone(&walker),
    };
    let filters = arguments.choice.read_filters();
    let guard = ProjectGuard {
        extra_names: arguments.name.clone(),
        recent_days: session.loaded.config.recent_days,
        filters,
        walker,
        cancel: cancel.clone(),
    };
    let search = ProjectSearch {
        provider,
        guard,
        filters,
    };
    Ok((session, search))
}

impl ProjectSearch {
    pub fn describe_work(&self) -> Work<'_> {
        Work::Folders {
            provider: &self.provider,
            guards: &self.guard,
        }
    }
}

impl MakeGuard for ProjectGuard {
    fn make_guard(&self, config: &Config) -> Arc<dyn Guard> {
        Arc::new(Self {
            recent_days: config.recent_days,
            ..self.clone()
        })
    }
}

fn choose_roots(
    arguments: &PurgeArgs,
    session: &mut Session,
    walker: &Walker,
) -> Result<DefaultRoots, Failure> {
    let named = |folders: Vec<PathBuf>| DefaultRoots {
        folders,
        ..DefaultRoots::default()
    };
    if let Some(path) = &arguments.path {
        if path.is_dir() {
            return Ok(named(vec![path.clone()]));
        }
        let path = clean_text(path.as_os_str());
        return Err(Failure::usage(format!(
            "'{path}' is not a folder that can be read. Give the folder that holds your projects"
        )));
    }
    let configured = &session.loaded.config.purge_paths;
    if !configured.is_empty() {
        return Ok(named(configured.clone()));
    }
    let roots = find_default_roots(&session.dirs, walker);
    if roots.folders.is_empty() {
        session.warnings.push(
            "no project folder was found in your home folder. Give one, such as 'deepwash purge PATH'".into(),
        );
    }
    Ok(roots)
}

pub fn start_walker(threads: Option<usize>) -> Result<Arc<Walker>, Failure> {
    let mounts = Arc::new(load_mounts()?);
    let walker = Walker::new(threads, mounts);
    let walker = walker.map_err(|error| Failure::new(Exit::SomeFailed, error))?;
    Ok(Arc::new(walker))
}

pub fn load_mounts() -> Result<Mounts, Failure> {
    Mounts::load().map_err(|error| {
        let message = format!("the mounted filesystems cannot be listed: {error}. Try again");
        Failure::new(Exit::SomeFailed, message)
    })
}
