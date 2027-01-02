use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use super::start::{NotStarted, Started, start};
use super::this_computer::describe_uninstaller_here;
use super::waiting::{Ending, Family, Look, Waiting};
use crate::applications::{RegistryKey, find_registered, is_registered};
use crate::exec::owner::command_line::write_for_a_person;
use crate::exec::owner::last_words::LastWords;
use crate::exec::owner::row::OwnerRow;
use crate::exec::owner::{OwnerError, OwnerTools};
use crate::model::{CancelToken, OwnerCommand, Size, Target};
use crate::platform::{find_windows_folder, list_programs_with_parents};

const PAUSE_BETWEEN_LOOKS: Duration = Duration::from_millis(250);
const NO_RIGHTS: &str = "Windows asked for the rights of the administrator and did not get them";
const REGISTRY_IS_SILENT: &str = "the registry does not tell any more what is installed";
const CANCELLED_BY_THE_PERSON: i32 = 1602;
const DONE: i32 = 0;

pub(in crate::exec::owner) fn run_uninstaller(
    tools: &OwnerTools,
    row: &OwnerRow,
    target: &Target,
    cancel: &CancelToken,
) -> Result<Size, OwnerError> {
    let (key, words) = read_what_was_shown(target)?;
    if tools.is_closed || !tools.asks_the_system {
        return Err(OwnerError::Changed);
    }
    compare_with_the_registry(target, &key)?;
    let windows = find_windows_folder().unwrap_or_default();
    let running_before = list_programs_with_parents();
    let running_before = running_before.into_iter().map(|(program, _)| program);
    let program = name_program(&words[0]);
    let started = start(&words[0], &words[1..].join(" "), &windows);
    let started = started.map_err(|problem| match problem {
        NotStarted::RightsRefused => OwnerError::NoRights {
            cause: NO_RIGHTS.into(),
            command: write_for_a_person(words),
        },
        NotStarted::Failed(error) => OwnerError::NotStarted {
            program: program.clone(),
            cause: error.to_string(),
        },
    })?;
    let family = Family::new(started.identify(), running_before);
    let ending = wait_for_its_end(&started, family, row.longest_time, &key, cancel);
    explain_ending(ending, started.read_code(), row, program)
}

fn read_what_was_shown(target: &Target) -> Result<(RegistryKey, &[String]), OwnerError> {
    let wrong = || OwnerError::WrongTarget("another item".into());
    let Target::Owner {
        extra,
        command_line,
        ..
    } = target
    else {
        return Err(wrong());
    };
    let key = extra.first().and_then(|key| RegistryKey::read(key));
    let key = key.filter(|_| !command_line.is_empty());
    Ok((key.ok_or_else(wrong)?, command_line))
}

fn compare_with_the_registry(target: &Target, key: &RegistryKey) -> Result<(), OwnerError> {
    let application = find_registered(key);
    let application = application.map_err(|error| OwnerError::NotAskedAgain(error.to_string()))?;
    let application = application.ok_or(OwnerError::Changed)?;
    let now = describe_uninstaller_here(&application).map_err(OwnerError::NotAskedAgain)?;
    if now == *target {
        return Ok(());
    }
    Err(OwnerError::Changed)
}

fn wait_for_its_end(
    started: &Started,
    mut family: Family,
    limit: Duration,
    key: &RegistryKey,
    cancel: &CancelToken,
) -> Ending {
    let first = started.identify();
    let beginning = Instant::now();
    let mut waiting = Waiting::new(limit);
    loop {
        let mut running = list_programs_with_parents();
        if started.has_ended() {
            running.retain(|(program, _)| *program != first);
        }
        let look = Look {
            is_registered: is_registered(key).ok(),
            is_open: family.has_a_running_member(&running),
            must_stop: cancel.is_cancelled(),
        };
        if let Some(ending) = waiting.find_ending(beginning.elapsed(), look) {
            return ending;
        }
        thread::sleep(PAUSE_BETWEEN_LOOKS);
    }
}

fn explain_ending(
    ending: Ending,
    code: Option<i32>,
    row: &OwnerRow,
    program: String,
) -> Result<Size, OwnerError> {
    let code = code.filter(|code| *code != DONE);
    let has_failed = row.command == OwnerCommand::MsiRemove
        && code.is_some_and(|code| code != CANCELLED_BY_THE_PERSON);
    Err(match ending {
        Ending::Gone => return Ok(Size::Unknown),
        Ending::StillInstalled if has_failed => OwnerError::Failed {
            program,
            code,
            last_words: LastWords::read(Some(""), Some(""), &[]),
        },
        Ending::StillInstalled => OwnerError::StillInstalled { program, code },
        Ending::StillOpen => OwnerError::StillOpen { program },
        Ending::TooLong => OwnerError::TooSlow {
            program,
            limit: row.longest_time,
        },
        Ending::NotKnown => OwnerError::Lost {
            program,
            cause: REGISTRY_IS_SILENT.into(),
        },
    })
}

fn name_program(file: &str) -> String {
    let name = PathBuf::from(file);
    let name = name.file_name().unwrap_or_default();
    format!("'{}'", crate::sanitize::clean_text(name))
}
