use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::answer::accepts_values;
use super::at_work::AtWork;
use super::command_line::{CommandLine, HOME_OF_ROOT, write_for_a_person, write_with_variables};
use super::entries::EntryAnswer;
use super::environment::Environment;
use super::last_words::{self, LastWords};
use super::row::{Emptied, OwnerRow};
use super::table::find_row_here;
use super::wait::run_to_its_end;
use super::{OwnerError, OwnerTools};
use crate::model::{CancelToken, PassedOn, SUDO, Size, Target, Tool};
use crate::safety::Cleared;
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
    if row.removes_entries() {
        let place = shown.place.ok_or(OwnerError::Changed)?;
        return super::entries::remove_here(tools, place, shown.values).map(Ran::done);
    }
    #[cfg(windows)]
    if !row.starts_a_program() {
        return act_through_windows(row, tools, cleared.target(), cancel);
    }
    #[cfg(not(windows))]
    let _ = cancel;
    let mut command = tools.prepare_command(&shown)?;
    let measured = shown.place.filter(|_| row.empties.frees_space());
    let measure_place = || measured.map(|place| measure(walker, place));
    let before = measure_place();
    if tools.uses_sudo_for(row) {
        tools.check_the_right(&shown)?;
    }
    let program = tools.find_program(row).ok_or(OwnerError::Changed)?;
    tools.ask_right_before(row, &program, (shown.values, shown.what_goes))?;
    let installed = tools.list_before(row)?;
    if let Some(reason) = shown.explain_refused_place(tools) {
        return Err(OwnerError::PlaceNotTrusted(reason));
    }
    let at_work = AtWork::note(write_with_variables(shown.words, shown.passed_on));
    let ended = run_to_its_end(&mut command, row.program, row.longest_time, Some(at_work))?;
    if row.removes_entries() {
        EntryAnswer::read(ended.output.as_deref(), ended.message.as_deref())?;
    }
    let code = ended.status.code();
    let nothing_was_left = code.is_some_and(|code| row.codes_when_nothing_is_left.contains(&code));
    let has_failed = !ended.status.success() && !nothing_was_left && !row.removes_entries();
    let failure = has_failed.then(|| {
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
    tools.check_that_it_went(row, &program, (shown.values, shown.what_goes))?;
    if row.command.belongs_to() == Tool::Optimize {
        return Ok(Ran::done(Size::Exact(0)));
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
        let row = find_row_here(*command);
        let row = row.filter(|row| accepts_values(row, extra));
        let row = row.filter(|row| place.is_none() == (row.empties == Emptied::Nothing));
        Ok(Self {
            row: row.ok_or_else(|| OwnerError::WrongTarget(command.name().into()))?,
            words: command_line,
            passed_on,
            values: extra,
            what_goes: shown.as_deref(),
            place: place.as_deref(),
        })
    }

    fn explain_refused_place(&self, tools: &OwnerTools) -> Option<String> {
        tools.explain_refused_place(self.row, self.place?, self.words)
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
        if self.leaves_to_its_account(row) {
            return Err(OwnerError::LeftToItsAccount);
        }
        let program = self.find_program(row).ok_or(OwnerError::Changed)?;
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
            let command = self.start_sudo(&self.choose_search_path(row));
            let mut command = command.map_err(|cause| shown.lack_rights(&cause))?;
            command.args([HOME_OF_ROOT, "-n", "--"]).arg(&program);
            command
        } else {
            let mut command = start_with(&program);
            self.choose_environment(row)?.replace_that_of(&mut command);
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

    pub(super) fn start_sudo(&self, search_path: &OsStr) -> Result<Command, String> {
        if let Some(cause) = &self.refused_rights {
            return Err(cause.clone());
        }
        let sudo = self.find_sudo().ok_or("sudo was not found")?;
        let mut command = start_with(&sudo);
        Environment::of_sudo(search_path.to_os_string()).replace_that_of(&mut command);
        command.current_dir(self.root());
        Ok(command)
    }

    fn check_the_right(&self, shown: &Shown) -> Result<(), OwnerError> {
        self.test_sudo().map_err(|cause| shown.lack_rights(&cause))
    }

    pub(in crate::exec) fn test_sudo(&self) -> Result<(), String> {
        let mut asked = self.start_sudo(&self.choose_search_path_for(true))?;
        asked.args(["-n", "-v"]);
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
        Err(format!("the right to run it could not be tested: {answer}"))
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts a program of the table of owner commands, which the gate has cleared, or of the table of fixed commands"
)]
pub(super) fn start_with(program: &Path) -> Command {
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
