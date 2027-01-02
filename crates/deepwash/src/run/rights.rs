use std::process;
use std::thread;
use std::time::Duration;

use deepwash_core::exec::{OwnerTools, RightsError};
use deepwash_core::model::{CancelToken, Item};
use deepwash_core::platform::{give_terminal_back, remember_terminal};
use deepwash_core::sanitize::clean_text;

use super::Findings;
use super::end_requests::EndRequests;
use crate::console::Console;
use crate::out::text::write_command;

const TIME_FOR_THE_SIGNAL: Duration = Duration::from_millis(200);
const ENDING: &str = "sudo asks for your password now, and Deepwash never sees it. \
    Ctrl-C stops the whole run.\n";
const ENDED_AT_THE_PASSWORD: &str = "\nDeepwash was asked to end before anything was started.\n";

pub fn needs_a_password(findings: &Findings) -> bool {
    iterate_who_needs_it(findings).next().is_some()
}

pub fn say_why_a_password_is_asked(findings: &Findings) -> String {
    let commands = iterate_who_needs_it(findings).filter_map(write_command);
    let commands: Vec<String> = commands.collect();
    say_why_commands_need_it(commands.iter().map(String::as_str))
}

pub fn say_why_commands_need_it<'a>(commands: impl Iterator<Item = &'a str>) -> String {
    let commands = commands.map(|command| format!("  {}\n", clean_text(command.as_ref())));
    let commands: String = commands.collect();
    format!("\nThese commands need the rights of the administrator:\n{commands}{ENDING}")
}

pub fn ask_for_rights(cancel: &CancelToken, must_stop: &dyn Fn() -> bool) -> OwnerTools {
    let mut tools = OwnerTools::of_this_computer();
    remember_terminal();
    let asked = tools.ask_for_administrator_rights(must_stop);
    give_terminal_back();
    match asked {
        Ok(()) => {}
        Err(RightsError::Interrupted) => cancel.cancel(),
        Err(_) => thread::sleep(TIME_FOR_THE_SIGNAL),
    }
    tools
}

pub fn ask_for_rights_in_text(
    reason: &str,
    cancel: &CancelToken,
    console: &mut Console,
) -> OwnerTools {
    console.tell(reason);
    let Ok(requests) = EndRequests::listen() else {
        return ask_for_rights(cancel, &|| false);
    };
    let tools = ask_for_rights(cancel, &|| requests.find_code().is_some());
    if let Some(code) = requests.find_code() {
        console.tell(ENDED_AT_THE_PASSWORD);
        process::exit(code);
    }
    tools
}

fn iterate_who_needs_it(findings: &Findings) -> impl Iterator<Item = &Item> {
    let ticked = findings.iterate_ticked();
    ticked.filter(|item| item.target.needs_a_password())
}
