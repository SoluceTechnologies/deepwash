use clap::CommandFactory;
use clap_complete::{Shell, generate};

use crate::cli::Cli;
use crate::console::Console;
use crate::exit::Exit;

pub fn print_completion(shell: Shell, console: &mut Console) -> Exit {
    let mut script = Vec::new();
    generate(shell, &mut Cli::command(), "deepwash", &mut script);
    console.deliver(&String::from_utf8_lossy(&script), Exit::Success)
}
