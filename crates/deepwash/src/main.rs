mod cli;
mod commands;
mod console;
mod exit;
mod interrupt;
mod out;
mod run;
mod session;
mod terminal;
mod tui;

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    commands::start(&arguments).into()
}
