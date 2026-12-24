use std::io::{self, IsTerminal};

use ratatui::crossterm::terminal::size;

#[derive(Debug, Clone, Copy)]
pub struct TerminalClues {
    pub reads_keys: bool,
    pub shows_a_screen: bool,
}

impl TerminalClues {
    pub fn read() -> Self {
        let is_on_screen = io::stdout().is_terminal() && understands_codes() && has_a_name();
        Self {
            reads_keys: io::stdin().is_terminal(),
            shows_a_screen: is_on_screen
                && size().is_ok_and(|(width, height)| width > 0 && height > 0),
        }
    }
}

#[cfg(unix)]
fn has_a_name() -> bool {
    std::env::var_os("TERM").is_some_and(|terminal| !terminal.is_empty())
}

#[cfg(windows)]
fn has_a_name() -> bool {
    true
}

#[cfg(unix)]
pub fn understands_codes() -> bool {
    std::env::var_os("TERM").is_none_or(|terminal| terminal != "dumb")
}

#[cfg(windows)]
pub fn understands_codes() -> bool {
    let is_dumb = std::env::var_os("TERM").is_some_and(|terminal| terminal == "dumb");
    !is_dumb && ratatui::crossterm::ansi_support::supports_ansi()
}
