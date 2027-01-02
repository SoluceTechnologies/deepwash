use std::ffi::OsStr;
use std::fs::File;
use std::path::{Path, PathBuf};

use super::TouchIdError;
use super::policy::{add_own_line, take_own_line_out};
use super::read::{Policies, TouchId, read_policy};
use crate::exec::OwnerTools;
use crate::exec::own_files::{remove_file, replace_private_file};
use crate::exec::owner::{DROP_PREPARED_POLICY, PREPARE_POLICY, PUT_POLICY};
use crate::platform::Dirs;

const PRIVATE_COPY: &str = "sudo_local.new";

#[derive(Debug, PartialEq, Eq)]
pub struct PolicyChange {
    pub file: PathBuf,
    pub contents: String,
    pub commands: Vec<String>,
    before: Option<String>,
}

pub fn plan_touch_id(
    tools: &OwnerTools,
    dirs: &Dirs,
    must_be_on: bool,
) -> Result<Option<PolicyChange>, TouchIdError> {
    let policies = Policies::read(tools)?;
    let before = policies.contents.as_deref().unwrap_or_default();
    let contents = match (must_be_on, policies.state) {
        (true, TouchId::Off) => add_own_line(before),
        (false, TouchId::On) => take_own_line_out(before),
        (true, _) | (false, TouchId::Off) => return Ok(None),
        (false, TouchId::OnByHand | TouchId::OnInSudoItself) => {
            return Err(TouchIdError::NotOurs {
                file: policies.asked_in,
            });
        }
    };
    let copy = locate_private_copy(dirs);
    Ok(Some(PolicyChange {
        file: policies.local,
        contents,
        commands: vec![
            tools.write_fixed(&PREPARE_POLICY, copy.as_os_str()),
            tools.write_fixed(&PUT_POLICY, OsStr::new("")),
        ],
        before: policies.contents,
    }))
}

pub fn change_touch_id(
    tools: &OwnerTools,
    dirs: &Dirs,
    change: &PolicyChange,
) -> Result<(), TouchIdError> {
    let policies = Policies::read(tools)?;
    if policies.contents != change.before {
        return Err(TouchIdError::Changed {
            file: change.file.clone(),
        });
    }
    let nothing_changed = |cause: String| TouchIdError::NothingChanged { cause };
    tools.test_sudo().map_err(nothing_changed)?;
    let placing = Placing {
        tools,
        policies: &policies,
        copy: &locate_private_copy(dirs),
        dirs,
    };
    placing.prepare(&change.contents)?;
    let Err(cause) = placing.put(&change.contents) else {
        return Ok(());
    };
    if placing.read_what_is_there() == Some(policies.contents.clone()) {
        placing.drop_prepared();
        return Err(nothing_changed(cause));
    }
    let before = change.before.as_deref().unwrap_or_default();
    let taken_back = placing.prepare(before);
    let taken_back = taken_back.map_err(|error| error.to_string());
    match taken_back.and_then(|()| placing.put(before)) {
        Ok(()) => Err(TouchIdError::TakenBack { cause }),
        Err(second_cause) => Err(TouchIdError::NotTakenBack {
            file: change.file.clone(),
            cause: format!("{cause}. Then: {second_cause}"),
        }),
    }
}

struct Placing<'a> {
    tools: &'a OwnerTools,
    policies: &'a Policies,
    copy: &'a Path,
    dirs: &'a Dirs,
}

impl Placing<'_> {
    fn prepare(&self, contents: &str) -> Result<(), TouchIdError> {
        replace_private_file(self.dirs, self.copy, contents.as_bytes())?;
        let prepared = self.tools.run_fixed(&PREPARE_POLICY, self.copy.as_os_str());
        let _ = remove_file(self.dirs, self.copy);
        let prepared = prepared
            .map_err(|error| error.to_string())
            .and_then(|()| self.check(&self.policies.prepared, contents));
        if let Err(cause) = prepared {
            self.drop_prepared();
            return Err(TouchIdError::NothingChanged { cause });
        }
        Ok(())
    }

    fn put(&self, contents: &str) -> Result<(), String> {
        let put = self.tools.run_fixed(&PUT_POLICY, OsStr::new(""));
        put.map_err(|error| error.to_string())?;
        self.check(&self.policies.local, contents)?;
        self.tools.test_sudo()
    }

    fn check(&self, file: &Path, contents: &str) -> Result<(), String> {
        let found = read_policy(file, self.tools).map_err(|error| error.to_string())?;
        if found.as_deref() != Some(contents) {
            return Err(format!("'{}' is not what was written", file.display()));
        }
        let reach_the_disk = File::open(file).and_then(|opened| opened.sync_all());
        reach_the_disk
            .map_err(|error| format!("'{}' may not be on the disk: {error}", file.display()))
    }

    fn read_what_is_there(&self) -> Option<Option<String>> {
        read_policy(&self.policies.local, self.tools).ok()
    }

    fn drop_prepared(&self) {
        let _ = self.tools.run_fixed(&DROP_PREPARED_POLICY, OsStr::new(""));
    }
}

pub(in crate::exec) fn locate_private_copy(dirs: &Dirs) -> PathBuf {
    dirs.state.join(PRIVATE_COPY)
}
