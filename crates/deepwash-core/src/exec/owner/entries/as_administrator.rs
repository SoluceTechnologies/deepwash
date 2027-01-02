use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::EntryAnswer;
use super::search::Entry;
use crate::exec::owner::OwnerTools;
use crate::exec::owner::row::OwnerRow;
use crate::exec::owner::table::find_row;
use crate::exec::{RemovalError, remove_path};
use crate::model::{Item, Method, OwnerCommand, Risk, Size, State, Target, Tool};
use crate::safety::{Gate, Guard, System};
use crate::sanitize::clean_text;
use crate::scan::Walker;

const NO_RIGHTS: &str = "this command runs only with the rights of the administrator. \
    Deepwash starts it itself, from 'deepwash clean'";
const CLOSED: &str =
    "DEEPWASH_SANDBOX or DEEPWASH_NO_OWNER_PROGRAMS is set, so nothing of the system is touched";
const CHANGED: &str = "it is no longer what the scan found. Scan again";

pub fn remove_as_the_administrator(rule: &str, expected: &str) -> EntryAnswer {
    let tools = OwnerTools::of_this_computer();
    if !tools.has_the_rights_of_the_administrator() {
        return EntryAnswer::leave_whole(NO_RIGHTS);
    }
    if tools.is_closed {
        return EntryAnswer::leave_whole(CLOSED);
    }
    let row = OwnerCommand::find(rule).and_then(|command| find_row(command, System::CURRENT));
    let Some(row) = row.filter(|row| row.starts_deepwash()) else {
        return EntryAnswer::leave_whole(format!(
            "'{}' names nothing that Deepwash cleans as the administrator on this system",
            clean_text(rule.as_ref())
        ));
    };
    match Gate::for_the_administrator() {
        Ok(gate) => tools.remove_entry(row, expected, gate),
        Err(reason) => EntryAnswer::leave_whole(reason),
    }
}

impl OwnerTools {
    fn has_the_rights_of_the_administrator(&self) -> bool {
        #[cfg(unix)]
        return rustix::process::geteuid().as_raw() == self.system_programs.administrator;
        #[cfg(windows)]
        return false;
    }

    pub(super) fn remove_entry(&self, row: &OwnerRow, expected: &str, gate: Gate) -> EntryAnswer {
        self.try_to_remove(row, expected, gate)
            .err()
            .unwrap_or(EntryAnswer::Removed)
    }

    fn try_to_remove(&self, row: &OwnerRow, expected: &str, gate: Gate) -> Result<(), EntryAnswer> {
        let leave = |reason: String| EntryAnswer::leave_whole(reason);
        let place = self
            .locate_entries(row)
            .ok_or_else(|| leave(CHANGED.into()))?;
        let place = self.open_place(&place).map_err(leave)?;
        let entries = self.find_entries(&place, None).map_err(leave)?;
        let mut same = entries.found.into_iter();
        let same = same.find(|entry| entry.fingerprint == expected);
        let entry = same.ok_or_else(|| leave(CHANGED.into()))?;
        let item = describe(&place, &entry);
        let guard = SameEntry {
            tools: self.clone(),
            place,
            entry,
        };
        let gate = gate.with_guard(Tool::Clean, Arc::new(guard));
        let cleared = gate.check(&item).map_err(EntryAnswer::leave_whole)?;
        let mounts = gate.load_mounts().map_err(EntryAnswer::leave_whole)?;
        let walker = Walker::new(None, mounts).map_err(EntryAnswer::leave_whole)?;
        gate.check_contents(&cleared, &walker)
            .map_err(EntryAnswer::leave_whole)?;
        remove_path(cleared).map_err(|error| {
            let reason = error.to_string();
            match error {
                RemovalError::PartlyRemoved { .. } => EntryAnswer::PartlyGone { reason },
                RemovalError::Refused(_) | RemovalError::NotRemoved { .. } => {
                    EntryAnswer::leave_whole(reason)
                }
            }
        })
    }
}

struct SameEntry {
    tools: OwnerTools,
    place: PathBuf,
    entry: Entry,
}

impl Guard for SameEntry {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        self.tools.open_place(&self.place)?;
        let found = self.tools.examine(&self.place, self.entry.name.clone());
        if found.as_ref() == Some(&self.entry) {
            Ok(())
        } else {
            Err(CHANGED.into())
        }
    }
}

fn describe(place: &Path, entry: &Entry) -> Item {
    Item {
        id: entry.fingerprint.clone(),
        tool: Tool::Clean,
        group: String::new(),
        label: entry.name.clone(),
        details: Vec::new(),
        reasons_not_ticked: Vec::new(),
        target: Target::Path {
            path: place.join(&entry.name),
            root: place.to_path_buf(),
            identity: entry.identity,
            method: Method::Delete,
        },
        size: Size::Unknown,
        risk: Risk::Costly,
        preselected: false,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
    }
}
