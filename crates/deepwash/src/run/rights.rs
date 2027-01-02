use std::thread;
use std::time::Duration;

use deepwash_core::exec::{OwnerTools, RightsError};
use deepwash_core::model::{CancelToken, Item};
use deepwash_core::sanitize::clean_text;

use super::Findings;

const TIME_FOR_THE_SIGNAL: Duration = Duration::from_millis(200);
const ENDING: &str = "sudo asks for your password now, and Deepwash never sees it. \
    Ctrl-C stops the whole run.\n";

pub fn needs_a_password(findings: &Findings) -> bool {
    iterate_who_needs_it(findings).next().is_some()
}

pub fn say_why_a_password_is_asked(findings: &Findings) -> String {
    let commands = iterate_who_needs_it(findings);
    let commands = commands.map(|item| format!("  {}\n", clean_text(item.label.as_ref())));
    let commands: String = commands.collect();
    format!("\nThese commands need the rights of the administrator:\n{commands}{ENDING}")
}

pub fn ask_for_rights(cancel: &CancelToken) -> OwnerTools {
    let mut tools = OwnerTools::of_this_computer();
    match tools.ask_for_administrator_rights() {
        Ok(()) => {}
        Err(RightsError::Interrupted) => cancel.cancel(),
        Err(_) => thread::sleep(TIME_FOR_THE_SIGNAL),
    }
    tools
}

fn iterate_who_needs_it(findings: &Findings) -> impl Iterator<Item = &Item> {
    let ticked = findings.iterate_ticked();
    ticked.filter(|item| item.target.needs_a_password())
}
