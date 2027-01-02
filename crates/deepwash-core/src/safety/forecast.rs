use std::collections::HashSet;
use std::sync::Arc;

use super::{Gate, GateError, Guard};
use crate::config::Loaded;
use crate::exec::Trash;
use crate::model::{Item, Method, Plan, State, Target, Tool, WhyNotAvailable};
use crate::platform::Dirs;
use crate::providers::{HOW_TO_REMOVE_FOR_GOOD, is_unknown_folder};

const NO_TRASH: &str = "no Trash for it";

struct AskedOnlyBeforeRemoval;

impl Guard for AskedOnlyBeforeRemoval {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        Ok(())
    }
}

pub fn mark_refused_items(plan: &mut Plan, dirs: &Dirs, loaded: &Loaded) -> Result<(), GateError> {
    mark_items_refused_by(
        Gate::new(dirs, loaded)?,
        &Trash::of_this_account(dirs),
        plan,
    );
    Ok(())
}

pub(super) fn mark_items_refused_by(gate: Gate, trash: &Trash, plan: &mut Plan) {
    let tools: HashSet<Tool> = plan.items.iter().map(|item| item.tool).collect();
    let gate = tools.into_iter().fold(gate, |gate, tool| {
        gate.with_guard(tool, Arc::new(AskedOnlyBeforeRemoval))
    });
    plan.items
        .retain(|item| !is_unknown_folder(item) || !must_stay(&gate, item));
    for item in &mut plan.items {
        if item.state != State::Available {
            continue;
        }
        let answer = match item.target {
            Target::Path { .. } => gate.check(item).map(|_| ()),
            Target::Owner { .. } => gate.check_folders_of_a_command(item),
            Target::Docker { .. } | Target::Report { .. } => Ok(()),
        };
        if let Err(refusal) = answer {
            item.state = State::Protected(refusal.describe());
        } else if let Some(reason) = explain_why_the_trash_refuses(item, trash) {
            item.state = State::Skipped(WhyNotAvailable::new(reason, NO_TRASH));
        }
    }
}

fn must_stay(gate: &Gate, item: &Item) -> bool {
    let location = item.find_path().and_then(|path| gate.locate(path).ok());
    location.is_none_or(|location| {
        gate.check_protected(&location).is_err() || gate.check_keep_list(&location).is_err()
    })
}

fn explain_why_the_trash_refuses(item: &Item, trash: &Trash) -> Option<String> {
    match &item.target {
        Target::Path {
            path,
            identity,
            method: Method::Trash,
            ..
        } => {
            let reason = trash.explain_why_it_stays(path, identity)?;
            Some(match item.tool {
                Tool::Installer => format!("{reason}. {HOW_TO_REMOVE_FOR_GOOD}"),
                Tool::Clean
                | Tool::Docker
                | Tool::Purge
                | Tool::Analyze
                | Tool::Uninstall
                | Tool::Optimize => reason,
            })
        }
        Target::Path { .. }
        | Target::Owner { .. }
        | Target::Docker { .. }
        | Target::Report { .. } => None,
    }
}
