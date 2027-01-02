use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::FixedCommand;
use super::table::GIVEN;
use crate::exec::owner::at_work::AtWork;
use crate::exec::owner::command_line::write_for_a_person;
use crate::exec::owner::environment::clear_environment;
use crate::exec::owner::last_words::LastWords;
use crate::exec::owner::run::start_with;
use crate::exec::owner::wait::run_to_its_end;
use crate::exec::owner::{OwnerError, OwnerTools};
use crate::model::SUDO;

const LONGEST_TIME: Duration = Duration::from_secs(300);

impl OwnerTools {
    pub(in crate::exec) fn write_fixed(&self, fixed: &FixedCommand, given: &OsStr) -> String {
        let program = self
            .find_fixed(fixed)
            .unwrap_or_else(|| PathBuf::from(fixed.program));
        let sudo = self.needs_sudo_for(fixed).then(|| SUDO.to_string());
        let arguments = self.fill_fixed(fixed, given).into_iter();
        let words = [program.into_os_string()].into_iter().chain(arguments);
        let words = words.map(|word| word.to_string_lossy().into_owned());
        write_for_a_person(&sudo.into_iter().chain(words).collect::<Vec<_>>())
    }

    pub(in crate::exec) fn run_fixed(
        &self,
        fixed: &FixedCommand,
        given: &OsStr,
    ) -> Result<(), OwnerError> {
        let program = self
            .find_fixed(fixed)
            .ok_or_else(|| OwnerError::NotStarted {
                program: fixed.program.into(),
                cause: "it was not found, or other accounts may change it".into(),
            })?;
        if !self.is_trusted(&program) {
            return Err(OwnerError::NotTrusted(fixed.program.into()));
        }
        let text = self.write_fixed(fixed, given);
        let search_path = self.choose_search_path_for(fixed.needs_administrator);
        let mut command = if self.needs_sudo_for(fixed) {
            let sudo = self.start_sudo(&search_path);
            let mut command = sudo.map_err(|cause| OwnerError::NoRights {
                cause,
                command: text.clone(),
            })?;
            command.arg("--").arg(&program);
            command
        } else {
            let mut command = start_with(&program);
            clear_environment(&mut command, &search_path);
            command
        };
        command
            .args(self.fill_fixed(fixed, given))
            .current_dir(self.root());
        let at_work = Some(AtWork::note(text));
        let ended = run_to_its_end(&mut command, fixed.program, LONGEST_TIME, at_work)?;
        if ended.status.success() {
            return Ok(());
        }
        Err(OwnerError::Failed {
            program: fixed.program.into(),
            code: ended.status.code(),
            last_words: LastWords::read(ended.message.as_deref(), ended.output.as_deref(), &[]),
        })
    }

    pub(in crate::exec) fn has_fixed(&self, fixed: &FixedCommand) -> bool {
        self.find_fixed(fixed).is_some()
    }

    fn find_fixed(&self, fixed: &FixedCommand) -> Option<PathBuf> {
        self.find_named_program(fixed.program, fixed.needs_administrator)
    }

    pub(in crate::exec) fn needs_sudo_for(&self, fixed: &FixedCommand) -> bool {
        fixed.needs_administrator && !self.is_administrator
    }

    fn fill_fixed(&self, fixed: &FixedCommand, given: &OsStr) -> Vec<OsString> {
        let fill = |argument: &&str| match argument.strip_prefix('/') {
            _ if *argument == GIVEN => given.to_os_string(),
            Some(below) => self.root().join(Path::new(below)).into_os_string(),
            None => argument.into(),
        };
        fixed.arguments.iter().map(fill).collect()
    }
}
