use std::env;
use std::ffi::OsString;
use std::io::{self, IsTerminal};
use std::time::Instant;

use clap::ColorChoice;
use deepwash_core::platform::forget_typed_input;

use super::analyze::analyze;
use super::clean::clean;
use super::completion::print_completion;
use super::config::show_config;
use super::docker::docker;
use super::elevated::remove_one_entry;
use super::history::show_history;
use super::installer::installer;
use super::optimize::optimize;
use super::overview::show_overview;
use super::parsing::{explain_parsing, make_error_safe_to_show, parse};
use super::purge::purge;
use super::remove::remove;
use super::rules::show_rules;
use super::status::show_status;
use super::touch_id::show_touch_id;
use super::uninstall::uninstall;
use super::update::show_update;
use crate::cli::{
    Cli, Command, can_be_applied, explain_misplaced_option, explain_missing_verb,
    explain_word_after_touchid, find_command, find_conflict, has_option, legacy_hint,
};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::interrupt::Interrupt;
use crate::out::json::Document;
use crate::out::text::{ColourClues, Painter};
use crate::out::way_out::WayOut;
use crate::terminal::{TerminalClues, understands_codes};
use crate::tui::{Opening, open};

const COMMANDS: [&str; 16] = [
    "analyze",
    "clean",
    "completion",
    "config",
    "docker",
    "elevated",
    "history",
    "installer",
    "optimize",
    "purge",
    "remove",
    "rules",
    "status",
    "touchid",
    "uninstall",
    "update",
];

pub fn start(arguments: &[OsString]) -> Exit {
    let started = Instant::now();
    let interrupt = Interrupt::default();
    let read_answer = || {
        interrupt.wait_for_answer(|| {
            let mut answer = String::new();
            io::stdin().read_line(&mut answer).map(|_| answer)
        })
    };
    let refuses_colours = has_option(arguments, "--no-color");
    let mut console = Console {
        results: &mut io::stdout(),
        messages: &mut io::stderr(),
        painter: Painter::choose(read_colour_clues(
            refuses_colours,
            io::stdout().is_terminal(),
        )),
        message_painter: Painter::choose(read_colour_clues(
            refuses_colours,
            io::stderr().is_terminal(),
        )),
        writes_json: has_option(arguments, "--json"),
        writes_details: has_option(arguments, "--debug"),
        are_results_on_screen: io::stdout().is_terminal(),
        forget_typed_input,
        read_answer: io::stdin().is_terminal().then_some(&read_answer),
    };
    let command = find_command(arguments).filter(|name| COMMANDS.contains(&name.as_str()));
    let command = command.as_deref();
    let refusal = legacy_hint(arguments)
        .or_else(|| explain_misplaced_option(arguments))
        .or_else(|| explain_missing_verb(arguments))
        .or_else(|| explain_word_after_touchid(arguments));
    if let Some(hint) = refusal {
        return fail(&mut console, command, true, &Failure::usage(hint));
    }
    let colours = if refuses_colours {
        ColorChoice::Never
    } else {
        ColorChoice::Auto
    };
    let cli = match parse(arguments, colours) {
        Ok(cli) => cli,
        Err(error) => {
            return match make_error_safe_to_show(arguments, colours, &error) {
                Ok(error) => explain_parsing(&mut console, command, &error),
                Err(failure) => fail(&mut console, command, true, &failure),
            };
        }
    };
    if let Some(conflict) = find_conflict(&cli) {
        let failure = Failure::usage(conflict);
        return fail(&mut console, command, true, &failure);
    }
    run(&cli, started, &interrupt, &mut console)
}

fn run(cli: &Cli, started: Instant, interrupt: &Interrupt, console: &mut Console) -> Exit {
    let global = &cli.global;
    let name = cli.command.as_ref().map(Command::name);
    if let Some(opening) = Opening::choose(cli.command.as_ref(), global, TerminalClues::read()) {
        return open(opening, started)
            .unwrap_or_else(|failure| fail(console, name, true, &failure));
    }
    let Some(command) = &cli.command else {
        interrupt.listen();
        return show_overview(&interrupt.cancel, console)
            .unwrap_or_else(|failure| fail(console, name, true, &failure));
    };
    let outcome = match command {
        Command::Clean(arguments) => {
            interrupt.listen();
            clean(arguments, global, &interrupt.cancel, console)
        }
        Command::Purge(arguments) => {
            interrupt.listen();
            purge(arguments, global, &interrupt.cancel, console)
        }
        Command::Docker(arguments) => {
            interrupt.listen();
            docker(arguments, global, &interrupt.cancel, console)
        }
        Command::Installer(arguments) => {
            interrupt.listen();
            installer(arguments, global, &interrupt.cancel, console)
        }
        Command::Uninstall(arguments) => {
            interrupt.listen();
            uninstall(arguments, global, &interrupt.cancel, console)
        }
        Command::Optimize(arguments) => {
            interrupt.listen();
            optimize(arguments, global, &interrupt.cancel, console)
        }
        Command::Analyze(arguments) => {
            interrupt.listen();
            analyze(arguments, &interrupt.cancel, console)
        }
        Command::Status(arguments) => {
            interrupt.listen();
            show_status(arguments, &interrupt.cancel, console)
        }
        Command::Rules { action } => show_rules(action.as_ref(), console),
        Command::TouchId => show_touch_id(console),
        Command::Update => {
            interrupt.listen();
            show_update(&interrupt.cancel, console)
        }
        Command::History => show_history(console),
        Command::Remove(arguments) => {
            interrupt.listen();
            remove(*arguments, global, &interrupt.cancel, console)
        }
        Command::Completion { shell } => Ok(print_completion(*shell, console)),
        Command::Config => show_config(console),
        Command::Elevated { rule, expect } => Ok(remove_one_entry(rule, expect, console)),
    };
    let dry_run = !global.may_remove();
    outcome.unwrap_or_else(|failure| fail(console, name, dry_run, &failure))
}

fn fail(console: &mut Console, command: Option<&str>, dry_run: bool, failure: &Failure) -> Exit {
    let way_out = command.map_or(WayOut::default(), WayOut::of_recorded);
    if command.is_none_or(can_be_applied) {
        console.report(failure, way_out);
    } else {
        console.report_problem(failure);
    }
    if !console.writes_json {
        return failure.exit;
    }
    let document = Document::of_failure(command, dry_run, failure);
    console.deliver_document(&document, failure.exit)
}

fn read_colour_clues(is_refused_by_option: bool, is_terminal: bool) -> ColourClues {
    ColourClues {
        is_terminal,
        understands_colours: is_terminal && understands_codes(),
        is_refused_by_option,
        is_refused_by_environment: env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()),
    }
}
