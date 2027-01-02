use std::env;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Sender};
use std::time::SystemTime;

use super::answer::Answer;
use super::computer::Computer;
use super::table::list_rows;
use super::task::Row;
use super::{Finding, Need};
use crate::applications::{LocalPaths, RegistryView};
use crate::exec::OwnerTools;
use crate::model::CancelToken;
use crate::parallel::share_between_threads;
use crate::platform::{Dirs, Mounts, list_registry_values};
use crate::safety::{Reach, System};

const CANCELLED: &str = "The check was cancelled";
const DEFECT: &str = "The check stopped. This is a defect in Deepwash, please report it";

pub fn check_upkeep(
    dirs: &Dirs,
    tools: &OwnerTools,
    cancel: &CancelToken,
    found: &Sender<Finding>,
) {
    let rows = list_rows(System::CURRENT);
    check_some(rows, dirs, tools, cancel, &|finding| {
        let _ = found.send(finding);
    });
}

pub(crate) fn check_one_task(
    id: &str,
    dirs: &Dirs,
    tools: &OwnerTools,
    cancel: &CancelToken,
) -> Option<Finding> {
    let rows = list_rows(System::CURRENT);
    let position = find_position(id)?;
    let (sender, found) = mpsc::channel();
    check_some(
        rows.get(position..=position)?,
        dirs,
        tools,
        cancel,
        &|finding| {
            let _ = sender.send(finding);
        },
    );
    found.try_recv().ok()
}

pub(crate) fn find_position(id: &str) -> Option<usize> {
    let mut rows = list_rows(System::CURRENT).iter();
    rows.position(|row| row.task.id == id)
}

fn check_some(
    rows: &'static [Row],
    dirs: &Dirs,
    tools: &OwnerTools,
    cancel: &CancelToken,
    tell: &(dyn Fn(Finding) + Sync),
) {
    let mounts = match Mounts::load() {
        Ok(mounts) => mounts,
        Err(error) => {
            let why = format!("The list of mounted disks cannot be read: {error}");
            for row in rows {
                tell(row.conclude(Answer::unknown(why.clone())));
            }
            return;
        }
    };
    let list_registry_values = |view: RegistryView, path: &str| {
        if tools.may_look_at_this_computer() {
            list_registry_values(view, path)
        } else {
            Ok(None)
        }
    };
    let reach = Reach::of_this_run();
    let computer = Computer {
        root: tools.find_made_up_root().unwrap_or(&reach.root),
        home: &dirs.home,
        local: LocalPaths::new(mounts, &dirs.home, reach.clone()),
        now: SystemTime::now(),
        is_administrator: tools.acts_as_root(),
        cancel,
        ask: &|question, files| tools.ask_about_upkeep(question, files, cancel),
        find_variable: &|name| env::var_os(name),
        list_registry_values: &list_registry_values,
    };
    check_rows(rows, &computer, tell);
}

pub(super) fn check_rows(
    rows: &'static [Row],
    computer: &Computer,
    tell: &(dyn Fn(Finding) + Sync),
) {
    share_between_threads(rows, rows.len(), "upkeep", &|position, _| {
        let row = &rows[position];
        let answer = if computer.cancel.is_cancelled() {
            Answer::unknown(CANCELLED)
        } else {
            let check = AssertUnwindSafe(|| (row.check)(computer));
            catch_unwind(check).unwrap_or_else(|_| Answer::unknown(DEFECT))
        };
        let is_cut = computer.cancel.is_cancelled()
            && matches!(answer.need, Need::NotNeeded(_) | Need::DoesNotApply(_));
        let answer = if is_cut {
            Answer::unknown(CANCELLED)
        } else {
            answer
        };
        tell(row.conclude(answer));
    });
}

impl Row {
    fn conclude(&'static self, answer: Answer) -> Finding {
        Finding {
            task: &self.task,
            need: answer.need,
            details: answer.details,
            hindrance: answer.hindrance,
        }
    }
}
