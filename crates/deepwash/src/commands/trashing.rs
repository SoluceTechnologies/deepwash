use std::path::Path;
use std::slice;
use std::sync::Arc;

use deepwash_core::config::Config;
use deepwash_core::exec::explain_missing_trash;
use deepwash_core::model::{CancelToken, State};
use deepwash_core::platform::{Dirs, is_elevated_by_sudo};
use deepwash_core::providers::analyze::{AnalyzeGuard, Marked, plan_removal};
use deepwash_core::safety::{Guard, mark_refused_items};

use super::walker::start_walker;
use crate::exit::Failure;
use crate::run::{MakeGuard, act_when_slow};
use crate::session::Session;

const NOT_WITH_SUDO: &str = "'analyze' moves only the files of your own account to the Trash, and administrator rights would let it take those of others. Run the same command without sudo";

pub fn explain_why_nothing_may_go(dirs: &Dirs) -> Option<String> {
    let refusal = is_elevated_by_sudo().then(|| NOT_WITH_SUDO.to_string());
    refusal.or_else(|| explain_missing_trash(dirs))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Allowed {
    pub holds_a_repository: bool,
}

pub fn ask_whether_it_may_go(
    root: &Path,
    mark: &Marked,
    say_that_the_gate_waits: impl FnOnce() + Send,
) -> Result<Allowed, String> {
    let session = Session::open().map_err(|failure| failure.message)?;
    let mut plan = plan_removal(root, slice::from_ref(mark));
    let asked = act_when_slow(say_that_the_gate_waits, || {
        mark_refused_items(&mut plan, &session.dirs, &session.loaded)
    });
    asked.map_err(|error| error.to_string())?;
    let mut allowed = Allowed::default();
    let marked = Arc::from([mark.clone()]);
    for item in plan.items {
        if let State::Protected(reason) | State::Skipped(reason) = item.state {
            return Err(reason.text);
        }
        let opened = open_trashing(&marked, &CancelToken::new());
        let (_, guard) = opened.map_err(|failure| failure.message)?;
        let repositories = guard.find_repositories(&item)?;
        allowed.holds_a_repository |= !repositories.is_empty();
    }
    Ok(allowed)
}

pub fn open_trashing(
    marked: &Arc<[Marked]>,
    cancel: &CancelToken,
) -> Result<(Session, AnalyzeGuard), Failure> {
    let session = Session::open()?;
    if let Some(reason) = explain_why_nothing_may_go(&session.dirs) {
        return Err(Failure::refused(reason));
    }
    let guard = AnalyzeGuard {
        marked: Arc::clone(marked),
        walker: start_walker(session.loaded.config.threads)?,
        cancel: cancel.clone(),
    };
    Ok((session, guard))
}

impl MakeGuard for AnalyzeGuard {
    fn make_guard(&self, _config: &Config) -> Arc<dyn Guard> {
        Arc::new(self.clone())
    }
}
