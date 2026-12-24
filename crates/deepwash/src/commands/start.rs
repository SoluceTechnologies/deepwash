use std::env;
use std::ffi::OsString;
use std::io::{self, IsTerminal};

use clap::error::ErrorKind;
use clap::{ColorChoice, CommandFactory, FromArgMatches};
use deepwash_core::platform::forget_typed_input;

use super::completion::print_completion;
use super::config::show_config;
use super::history::show_history;
use super::purge::purge;
use crate::cli::{
    Cli, Command, explain_misplaced_option, find_command, find_conflict, has_option, legacy_hint,
};
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::interrupt::Interrupt;
use crate::out::json::Document;
use crate::out::text::{ColourClues, Painter};

const COMMANDS: [&str; 6] = [
    "clean",
    "completion",
    "config",
    "docker",
    "history",
    "purge",
];

pub fn start(arguments: &[OsString]) -> Exit {
    let interrupt = Interrupt::default();
    let read_answer = || {
        interrupt.wait_for_answer(|| {
            let mut answer = String::new();
            io::stdin().read_line(&mut answer).map(|_| answer)
        })
    };
    let refuses_colours = has_option(arguments, &["--no-color"]);
    let mut console = Console {
        results: &mut io::stdout(),
        messages: &mut io::stderr(),
        painter: Painter::choose(read_colour_clues(refuses_colours)),
        writes_json: has_option(arguments, &["--json"]),
        writes_details: has_option(arguments, &["--debug"]),
        are_results_on_screen: io::stdout().is_terminal(),
        forget_typed_input,
        read_answer: io::stdin().is_terminal().then_some(&read_answer),
    };
    let command = find_command(arguments).filter(|name| COMMANDS.contains(&name.as_str()));
    let command = command.as_deref();
    let refusal = legacy_hint(arguments).or_else(|| explain_misplaced_option(arguments));
    if let Some(hint) = refusal {
        return fail(&mut console, command, true, &Failure::usage(hint));
    }
    let colours = if refuses_colours {
        ColorChoice::Never
    } else {
        ColorChoice::Auto
    };
    let program = [OsString::from("deepwash")];
    let parsed = Cli::command()
        .color(colours)
        .try_get_matches_from(program.iter().chain(arguments))
        .and_then(|matches| Cli::from_arg_matches(&matches));
    let cli = match parsed {
        Ok(cli) => cli,
        Err(error) => return explain_parsing(&mut console, command, &error),
    };
    if let Some(conflict) = find_conflict(&cli) {
        let failure = Failure::usage(conflict);
        return fail(&mut console, command, true, &failure);
    }
    run(&cli, &interrupt, &mut console)
}

fn run(cli: &Cli, interrupt: &Interrupt, console: &mut Console) -> Exit {
    let global = &cli.global;
    let Some(command) = &cli.command else {
        let help = Cli::command().render_help().to_string();
        return console.deliver(&help, Exit::Success);
    };
    let outcome = match command {
        Command::Purge(arguments) => {
            interrupt.listen();
            purge(arguments, global, &interrupt.cancel, console)
        }
        Command::History => show_history(console),
        Command::Completion { shell } => Ok(print_completion(*shell, console)),
        Command::Config => show_config(console),
    };
    let dry_run = !global.may_remove();
    outcome.unwrap_or_else(|failure| fail(console, Some(command.name()), dry_run, &failure))
}

fn fail(console: &mut Console, command: Option<&str>, dry_run: bool, failure: &Failure) -> Exit {
    console.report(failure);
    if !console.writes_json {
        return failure.exit;
    }
    let document = Document::of_failure(command, dry_run, failure);
    console.deliver_document(&document, failure.exit)
}

fn explain_parsing(console: &mut Console, command: Option<&str>, error: &clap::Error) -> Exit {
    let _ = error.print();
    if matches!(
        error.kind(),
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
    ) {
        return Exit::Success;
    }
    if !console.writes_json {
        return Exit::BadUsage;
    }
    let failure = Failure::usage(error.render());
    let document = Document::of_failure(command, true, &failure);
    console.deliver_document(&document, Exit::BadUsage)
}

fn read_colour_clues(is_refused_by_option: bool) -> ColourClues {
    let is_dumb = env::var_os("TERM").is_some_and(|terminal| terminal == "dumb");
    ColourClues {
        is_terminal: io::stdout().is_terminal(),
        understands_colours: cfg!(unix) && !is_dumb,
        is_refused_by_option,
        is_refused_by_environment: env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()),
    }
}
