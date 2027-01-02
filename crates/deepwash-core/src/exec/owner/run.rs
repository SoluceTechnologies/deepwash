use std::io;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::answer::accepts_values;
use super::at_work::AtWork;
use super::command_line::{CommandLine, write_for_a_person};
use super::environment::clear_environment;
use super::error::cut_to_the_last_lines;
use super::row::OwnerRow;
use super::table::find_row;
use super::wait::run_to_its_end;
use super::{OwnerError, OwnerTools};
use crate::model::{CancelToken, SUDO, Size, Target};
use crate::safety::{Cleared, System};
use crate::scan::Walker;

const LONGEST_CHECK_OF_THE_RIGHT: Duration = Duration::from_secs(60);

pub fn run_owner_command(
    cleared: Cleared,
    tools: &OwnerTools,
    walker: &Walker,
) -> Result<Size, OwnerError> {
    let shown = Shown::read(cleared.target())?;
    let row = shown.row;
    let mut command = tools.prepare_command(&shown)?;
    let before = measure(walker, shown.place);
    if tools.uses_sudo_for(row) {
        tools.check_the_right(&shown)?;
    }
    let at_work = AtWork::note(write_for_a_person(shown.words));
    let ended = run_to_its_end(&mut command, row.program, row.longest_time)?;
    drop(at_work);
    if !ended.status.success() {
        let code = ended.status.code();
        return Err(OwnerError::from_end(
            row.program,
            code,
            &ended.output,
            &ended.message,
        ));
    }
    let went = count_what_went(before, measure(walker, shown.place));
    Ok(if row.also_changes.is_empty() {
        went
    } else {
        went.as_lower_bound()
    })
}

struct Shown<'target> {
    row: &'static OwnerRow,
    words: &'target [String],
    values: &'target [String],
    place: &'target Path,
}

impl<'target> Shown<'target> {
    fn read(target: &'target Target) -> Result<Self, OwnerError> {
        let Target::Owner {
            command,
            command_line,
            extra,
            place: Some(place),
            ..
        } = target
        else {
            return Err(OwnerError::WrongTarget("another item".into()));
        };
        let row = find_row(*command, System::CURRENT);
        let row = row.filter(|row| accepts_values(row.question.as_ref(), extra));
        Ok(Self {
            row: row.ok_or_else(|| OwnerError::WrongTarget(command.name().into()))?,
            words: command_line,
            values: extra,
            place,
        })
    }

    fn lack_rights(&self, cause: &str) -> OwnerError {
        OwnerError::NoRights {
            cause: cause.to_string(),
            command: write_for_a_person(self.words),
        }
    }
}

impl OwnerTools {
    fn prepare_command(&self, shown: &Shown) -> Result<Command, OwnerError> {
        let row = shown.row;
        let uses_sudo = self.uses_sudo_for(row);
        let program = self.find_program(row).ok_or(OwnerError::Changed)?;
        if !self.is_trusted(&program) {
            return Err(OwnerError::NotTrusted(row.program.into()));
        }
        let program_as_text = program.to_str().ok_or(OwnerError::Changed)?;
        let place = shown.place.to_str().ok_or(OwnerError::Changed)?;
        let kept = self.list_kept_variables(row);
        let kept = kept.map_err(|_| OwnerError::Changed)?;
        let command_line = CommandLine::fill(row, place, shown.values, kept);
        if command_line.list_words(program_as_text, uses_sudo) != shown.words {
            return Err(OwnerError::Changed);
        }
        let mut command = if uses_sudo {
            let mut command = self.start_sudo(shown)?;
            command.arg("--").arg(&program);
            command
        } else {
            let mut command = start_with(&program);
            clear_environment(&mut command, &self.choose_search_path(row));
            command
        };
        command
            .envs(command_line.variables)
            .args(&command_line.arguments)
            .current_dir(self.root());
        Ok(command)
    }

    fn start_sudo(&self, shown: &Shown) -> Result<Command, OwnerError> {
        if let Some(cause) = &self.refused_rights {
            return Err(shown.lack_rights(cause));
        }
        let sudo = self.find_sudo();
        let sudo = sudo.ok_or_else(|| shown.lack_rights("sudo was not found"))?;
        let mut command = start_with(&sudo);
        clear_environment(&mut command, &self.choose_search_path(shown.row));
        command.arg("-n").current_dir(self.root());
        Ok(command)
    }

    fn check_the_right(&self, shown: &Shown) -> Result<(), OwnerError> {
        let mut asked = self.start_sudo(shown)?;
        asked.arg("-v");
        match run_to_its_end(&mut asked, SUDO, LONGEST_CHECK_OF_THE_RIGHT) {
            Ok(ended) if ended.status.success() => Ok(()),
            Ok(ended) => Err(shown.lack_rights(&cut_to_the_last_lines(&ended.message))),
            Err(error) => Err(shown.lack_rights(&error.to_string())),
        }
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts a program of the table of owner commands, which the gate has cleared"
)]
fn start_with(program: &Path) -> Command {
    Command::new(program)
}

fn measure(walker: &Walker, place: &Path) -> Size {
    if place
        .symlink_metadata()
        .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
    {
        return Size::Exact(0);
    }
    walker.measure(place, &CancelToken::new()).size
}

pub(super) fn count_what_went(before: Size, after: Size) -> Size {
    let went = before.known_bytes().saturating_sub(after.known_bytes());
    match (before, after) {
        (Size::Unknown, _) | (_, Size::Unknown) => Size::Unknown,
        (Size::AtLeast(_), _) => Size::AtLeast(went),
        (_, Size::AtLeast(_)) => Size::Unknown,
        (Size::Estimated(_), _) | (_, Size::Estimated(_)) => Size::Estimated(went),
        (Size::Exact(_), Size::Exact(_)) => Size::Exact(went),
    }
}
