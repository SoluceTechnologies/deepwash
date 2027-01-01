mod cli;
mod commands;
mod console;
mod exit;
mod interrupt;
mod out;
mod run;
mod session;
mod terminal;
mod tool_map;
mod tui;

use std::env;
use std::process::ExitCode;

#[cfg(target_env = "musl")]
#[global_allocator]
static FAST_WITH_MANY_THREADS: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    commands::start(&arguments).into()
}
