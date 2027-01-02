use std::env;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use super::answer::Answer;
use super::computer::Computer;
use super::table::list_rows;
use super::task::Row;
use super::{Finding, Need};
use crate::applications::LocalPaths;
use crate::exec::ask;
use crate::model::CancelToken;
use crate::parallel::share_between_threads;
use crate::platform::{Dirs, Mounts, is_root_user, list_registry_values};
use crate::safety::System;

const ROOT: &str = "/";
const CANCELLED: &str = "The check was cancelled";
const DEFECT: &str = "The check stopped. This is a defect in Deepwash, please report it";

pub fn check_upkeep(dirs: &Dirs, cancel: &CancelToken, found: &Sender<Finding>) {
    let rows = list_rows(System::CURRENT);
    let mounts = match Mounts::load() {
        Ok(mounts) => mounts,
        Err(error) => {
            let why = format!("The list of mounted disks cannot be read: {error}");
            for row in rows {
                let _ = found.send(row.conclude(Answer::unknown(why.clone())));
            }
            return;
        }
    };
    let computer = Computer {
        root: Path::new(ROOT),
        home: &dirs.home,
        local: LocalPaths::new(mounts, &dirs.home),
        now: SystemTime::now(),
        is_administrator: is_root_user(),
        cancel,
        ask: &|question, files| ask(question, files, cancel),
        find_variable: &|name| env::var_os(name),
        list_registry_values: &list_registry_values,
    };
    check_rows(rows, &computer, found);
}

pub(super) fn check_rows(rows: &'static [Row], computer: &Computer, found: &Sender<Finding>) {
    share_between_threads(rows, rows.len(), "upkeep", &|position, _| {
        let row = &rows[position];
        let answer = if computer.cancel.is_cancelled() {
            Answer::unknown(CANCELLED)
        } else {
            let check = AssertUnwindSafe(|| (row.check)(computer));
            catch_unwind(check).unwrap_or_else(|_| Answer::unknown(DEFECT))
        };
        let is_cut = computer.cancel.is_cancelled() && matches!(answer.need, Need::NotNeeded(_));
        let answer = if is_cut {
            Answer::unknown(CANCELLED)
        } else {
            answer
        };
        let _ = found.send(row.conclude(answer));
    });
}

impl Row {
    fn conclude(&'static self, answer: Answer) -> Finding {
        Finding {
            task: &self.task,
            need: answer.need,
            details: answer.details,
        }
    }
}
