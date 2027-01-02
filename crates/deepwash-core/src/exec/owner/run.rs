use std::io;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::answer::accepts_values;
use super::at_work::AtWork;
use super::command_line::{CommandLine, write_for_a_person, write_with_variables};
use super::environment::clear_environment;
use super::last_words::{self, LastWords};
use super::row::OwnerRow;
use super::table::find_row;
use super::wait::run_to_its_end;
use super::{OwnerError, OwnerTools};
use crate::model::{CancelToken, PassedOn, SUDO, Size, Target};
use crate::safety::{Cleared, System};
use crate::scan::Walker;

const LONGEST_CHECK_OF_THE_RIGHT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ran {
    pub freed: Size,
    pub needs_a_restart: bool,
}

impl Ran {
    fn done(freed: Size) -> Self {
        Self {
            freed,
            needs_a_restart: false,
        }
    }
}

pub fn run_owner_command(
    cleared: Cleared,
    tools: &OwnerTools,
    walker: &Walker,
    cancel: &CancelToken,
) -> Result<Ran, OwnerError> {
    let shown = Shown::read(cleared.target())?;
    let row = shown.row;
    #[cfg(windows)]
    if !row.starts_a_program() {
        return act_through_windows(row, tools, cleared.target(), cancel);
    }
    #[cfg(not(windows))]
    let _ = cancel;
    let mut command = tools.prepare_command(&shown)?;
    let measure_place = || shown.place.map(|place| measure(walker, place));
    let before = measure_place();
    if tools.uses_sudo_for(row) {
        tools.check_the_right(&shown)?;
    }
    let program = tools.find_program(row).ok_or(OwnerError::Changed)?;
    tools.ask_right_before(row, &program, (shown.values, shown.what_goes))?;
    let installed = tools.list_before(row)?;
    let at_work = AtWork::note(write_with_variables(shown.words, shown.passed_on));
    let ended = run_to_its_end(&mut command, row.program, row.longest_time, Some(at_work))?;
    let code = ended.status.code();
    let nothing_was_left = code.is_some_and(|code| row.codes_when_nothing_is_left.contains(&code));
    let failure = (!ended.status.success() && !nothing_was_left).then(|| {
        let (message, output) = (ended.message.as_deref(), ended.output.as_deref());
        OwnerError::Failed {
            program: row.program.to_string(),
            code,
            last_words: LastWords::read(message, output, shown.passed_on),
        }
    });
    let told = failure.as_ref().map(|failure| format!(", and {failure}"));
    tools.compare_afterwards(row, shown.values, &installed, &told.unwrap_or_default())?;
    if let Some(failure) = failure {
        return Err(failure);
    }
    let after = measure_place();
    let Some((before, after)) = before.zip(after) else {
        return Ok(Ran::done(Size::Unknown));
    };
    let went = count_what_went(before, after);
    Ok(Ran::done(if row.also_changes.is_empty() {
        went
    } else {
        went.as_lower_bound()
    }))
}

#[cfg(windows)]
fn act_through_windows(
    row: &OwnerRow,
    tools: &OwnerTools,
    target: &Target,
    cancel: &CancelToken,
) -> Result<Ran, OwnerError> {
    use super::recycle_bin::empty_the_recycle_bin;
    use super::registered::run::run_uninstaller;
    use super::store::remove_store_package;
    use crate::model::OwnerCommand;

    match row.command {
        OwnerCommand::StoreRemove => remove_store_package(tools, target).map(Ran::done),
        OwnerCommand::MsiRemove | OwnerCommand::RegisteredUninstaller => {
            run_uninstaller(tools, row, target, cancel)
        }
        _ => empty_the_recycle_bin(tools, target).map(Ran::done),
    }
}

struct Shown<'target> {
    row: &'static OwnerRow,
    words: &'target [String],
    passed_on: &'target [PassedOn],
    values: &'target [String],
    what_goes: Option<&'target str>,
    place: Option<&'target Path>,
}

impl<'target> Shown<'target> {
    fn read(target: &'target Target) -> Result<Self, OwnerError> {
        let Target::Owner {
            command,
            command_line,
            passed_on,
            extra,
            place,
            shown,
            ..
        } = target
        else {
            return Err(OwnerError::WrongTarget("another item".into()));
        };
        let row = find_row(*command, System::CURRENT);
        let row =
            row.filter(|row| accepts_values(row, extra) && command.uninstalls() == place.is_none());
        Ok(Self {
            row: row.ok_or_else(|| OwnerError::WrongTarget(command.name().into()))?,
            words: command_line,
            passed_on,
            values: extra,
            what_goes: shown.as_deref(),
            place: place.as_deref(),
        })
    }

    fn lack_rights(&self, cause: &str) -> OwnerError {
        let command = write_for_a_person(self.words);
        OwnerError::NoRights {
            cause: cause.to_string(),
            command: if self.row.command.uninstalls() {
                format!("{command} (it removes {})", self.values.join(", "))
            } else {
                command
            },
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
        let place = shown.place.unwrap_or(Path::new(""));
        let place = place.to_str().ok_or(OwnerError::Changed)?;
        let command_line = CommandLine::fill(row, place, shown.values);
        let passed_on = self.list_passed_on(row);
        if command_line.list_words(program_as_text, uses_sudo) != shown.words
            || passed_on != shown.passed_on
        {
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
        let passed_on = passed_on.iter();
        command
            .envs(passed_on.map(|variable| (variable.name(), variable.reveal())))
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
        let answer = match run_to_its_end(&mut asked, SUDO, LONGEST_CHECK_OF_THE_RIGHT, None) {
            Ok(ended) if ended.status.success() => return Ok(()),
            Ok(ended) => last_words::cut(&ended.message.unwrap_or_default()),
            Err(error) => error.to_string(),
        };
        let answer = if answer.is_empty() {
            "sudo refused without a reason"
        } else {
            &answer
        };
        Err(shown.lack_rights(&format!(
            "the right to run it could not be tested: {answer}"
        )))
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
