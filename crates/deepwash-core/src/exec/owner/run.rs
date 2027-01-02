use std::io;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::thread;
use std::time::{Duration, Instant};

use super::answer::accepts_values;
use super::command_line::{CommandLine, write_for_a_person};
use super::environment::clear_environment;
use super::error::cut_to_the_last_lines;
use super::row::OwnerRow;
use super::table::find_row;
use super::tail::Tail;
use super::{OwnerError, OwnerTools};
use crate::exec::probe::RunningProgram;
use crate::model::{CancelToken, Size, Target};
use crate::safety::{Cleared, System};
use crate::scan::Walker;

const KEPT_OUTPUT: usize = 4_000;
const PAUSE_BETWEEN_CHECKS: Duration = Duration::from_millis(5);
const PATIENCE_AFTER_THE_END: Duration = Duration::from_secs(1);
const CODE_OF_SUDO: i32 = 1;
const STARTS_OF_A_REFUSAL: [&str; 2] = ["sudo: ", "sudo-rs: "];

pub(super) struct Ended {
    status: ExitStatus,
    output: String,
    message: String,
}

pub fn run_owner_command(
    cleared: Cleared,
    tools: &OwnerTools,
    walker: &Walker,
) -> Result<Size, OwnerError> {
    let shown = Shown::read(cleared.target())?;
    let mut command = tools.prepare_command(&shown)?;
    let before = measure(walker, shown.place);
    let row = shown.row;
    let ended = wait_for_the_end(&mut command, row.program, row.longest_time)?;
    if ended.status.success() {
        return Ok(count_what_went(before, measure(walker, shown.place)));
    }
    if tools.uses_sudo_for(row) && ended.is_refused_by_sudo() {
        return Err(shown.lack_rights(&cut_to_the_last_lines(&ended.message)));
    }
    let code = ended.status.code();
    Err(OwnerError::from_end(
        row.program,
        code,
        &ended.output,
        &ended.message,
    ))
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
            place,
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
        let program_as_text = program.to_str().ok_or(OwnerError::Changed)?;
        let place = shown.place.to_str().ok_or(OwnerError::Changed)?;
        let command_line = CommandLine::fill(row, place, shown.values);
        if command_line.list_words(program_as_text, uses_sudo) != shown.words {
            return Err(OwnerError::Changed);
        }
        let mut command = if uses_sudo {
            if let Some(cause) = &self.refused_rights {
                return Err(shown.lack_rights(cause));
            }
            let sudo = self.find_sudo();
            let sudo = sudo.ok_or_else(|| shown.lack_rights("sudo was not found"))?;
            let mut command = start_with(&sudo);
            command.args(["-n", "--"]).arg(&program);
            command
        } else {
            start_with(&program)
        };
        let search_path = self.choose_search_path(row);
        clear_environment(&mut command, &search_path, row.kept_variables);
        command
            .envs(command_line.variables)
            .args(&command_line.arguments)
            .current_dir(self.root());
        Ok(command)
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts a program of the table of owner commands, which the gate has cleared"
)]
fn start_with(program: &Path) -> Command {
    Command::new(program)
}

pub(super) fn wait_for_the_end(
    command: &mut Command,
    program: &str,
    limit: Duration,
) -> Result<Ended, OwnerError> {
    let program = program.to_string();
    let fail = |error: io::Error| OwnerError::NotStarted {
        program: program.clone(),
        cause: error.to_string(),
    };
    let mut running = RunningProgram::start(command, false).map_err(fail)?;
    let started = Instant::now();
    let output = Tail::follow(running.child.stdout.take(), KEPT_OUTPUT);
    let message = Tail::follow(running.child.stderr.take(), KEPT_OUTPUT);
    let lose = |error: io::Error| OwnerError::Lost {
        program: program.clone(),
        cause: error.to_string(),
    };
    loop {
        if let Some(status) = running.find_end().map_err(lose)? {
            return Ok(Ended {
                status,
                output: output.read(PATIENCE_AFTER_THE_END),
                message: message.read(PATIENCE_AFTER_THE_END),
            });
        }
        if started.elapsed() >= limit {
            return Err(OwnerError::TooSlow { program, limit });
        }
        thread::sleep(PAUSE_BETWEEN_CHECKS);
    }
}

impl Ended {
    fn is_refused_by_sudo(&self) -> bool {
        let message = self.message.trim_start();
        self.status.code() == Some(CODE_OF_SUDO)
            && self.output.is_empty()
            && STARTS_OF_A_REFUSAL
                .iter()
                .any(|start| message.starts_with(start))
    }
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
