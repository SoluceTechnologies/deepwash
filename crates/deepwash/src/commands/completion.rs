use clap_complete::{Shell, generate};

use crate::cli::build_command;
use crate::console::Console;
use crate::exit::Exit;

pub fn print_completion(shell: Shell, console: &mut Console) -> Exit {
    let mut script = Vec::new();
    generate(shell, &mut build_command(), "deepwash", &mut script);
    console.deliver(&String::from_utf8_lossy(&script), Exit::Success)
}
