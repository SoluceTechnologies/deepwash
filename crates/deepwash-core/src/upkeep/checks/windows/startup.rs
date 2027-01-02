use std::path::Path;

use crate::applications::RegistryView;
use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::checks::program::{Presence, look_for_program, note_what_was_left_out};
use crate::upkeep::computer::Computer;

const KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const ENDING_OF_PROGRAMS: &str = ".exe";
const VIEWS: [RegistryView; 3] = [
    RegistryView::User,
    RegistryView::Machine64,
    RegistryView::Machine32,
];

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let mut search = Search::default();
    let mut left_out = 0;
    for view in VIEWS {
        let values = match (computer.list_registry_values)(view, KEY) {
            Ok(values) => values.unwrap_or_default(),
            Err(error) => {
                search.doubts.push(format!("{KEY}: {error}"));
                continue;
            }
        };
        for value in values {
            let command = value.text.unwrap_or_default();
            match look_for_command(computer, &command) {
                Presence::Here => {}
                Presence::Gone => {
                    let program = leave_out_arguments(&command);
                    search.found.push(format!("{}: {program}", value.name));
                }
                Presence::NotInPath => left_out += 1,
                Presence::Unsure(why) => search.doubts.push(format!("{}: {why}", value.name)),
            }
        }
    }
    let describe = |count| {
        let one = "program to start at login is";
        let programs = count_things(count, one, "programs to start at login are");
        format!("{programs} not there any more")
    };
    note_what_was_left_out(&mut search, left_out);
    search.judge(
        describe,
        "No program to start at login was found to be gone",
    )
}

fn look_for_command(computer: &Computer, command: &str) -> Presence {
    let Some(command) = expand_variables(computer, command.trim()) else {
        return Presence::Unsure("it names a variable that is not set".into());
    };
    if command.is_empty() {
        return Presence::Here;
    }
    if let Some(quoted) = command.strip_prefix('"') {
        return look_for_program(computer, quoted.split('"').next().unwrap_or_default());
    }
    if !Path::new(&command).is_absolute() {
        let name = command.split_whitespace().next().unwrap_or_default();
        return look_for_program(computer, name);
    }
    look_for_each_beginning(computer, &command)
}

fn leave_out_arguments(command: &str) -> &str {
    let command = command.trim();
    if let Some(quoted) = command.strip_prefix('"') {
        return quoted.split('"').next().unwrap_or_default();
    }
    let lowercase = command.to_ascii_lowercase();
    match lowercase.find(ENDING_OF_PROGRAMS) {
        Some(start) => &command[..start + ENDING_OF_PROGRAMS.len()],
        None => command.split_whitespace().next().unwrap_or_default(),
    }
}

fn look_for_each_beginning(computer: &Computer, command: &str) -> Presence {
    let spaces = command.match_indices(' ').map(|(place, _)| place);
    let mut answer = Presence::Gone;
    for end in spaces.chain([command.len()]) {
        let beginning = &command[..end];
        let with_ending = format!("{beginning}{ENDING_OF_PROGRAMS}");
        for program in [beginning, &with_ending] {
            match look_for_program(computer, program) {
                Presence::Here if is_folder(computer, program) => {}
                Presence::Here => return Presence::Here,
                Presence::Gone => {}
                unsure => answer = unsure,
            }
        }
    }
    answer
}

fn is_folder(computer: &Computer, path: &str) -> bool {
    computer.local.is_folder(Path::new(path)).unwrap_or(false)
}

fn expand_variables(computer: &Computer, command: &str) -> Option<String> {
    let mut expanded = String::new();
    let mut rest = command;
    while let Some((before, after)) = rest.split_once('%') {
        let (name, after) = after.split_once('%')?;
        let value = (computer.find_variable)(name)?;
        expanded.push_str(before);
        expanded.push_str(value.to_str()?);
        rest = after;
    }
    expanded.push_str(rest);
    Some(expanded)
}
