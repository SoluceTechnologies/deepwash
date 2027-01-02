use std::io::{self, Stdout, Write, stdout};

use deepwash_core::platform::forget_typed_input;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::cursor::Show;
use ratatui::crossterm::event::{
    DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
    enable_raw_mode, size,
};

use super::clipboard::write_for_the_clipboard;
use crate::tui::app::App;

pub struct LiveScreen {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    is_open: bool,
}

impl LiveScreen {
    pub fn enter() -> io::Result<Self> {
        let mut screen = Self {
            terminal: Terminal::new(CrosstermBackend::new(stdout()))?,
            is_open: true,
        };
        screen.take_the_terminal()?;
        Ok(screen)
    }

    pub fn open_again(&mut self) -> io::Result<()> {
        self.terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
        self.take_the_terminal()
    }

    fn take_the_terminal(&mut self) -> io::Result<()> {
        self.is_open = true;
        enable_raw_mode()?;
        execute!(
            stdout(),
            EnterAlternateScreen,
            Clear(ClearType::All),
            EnableMouseCapture,
            EnableBracketedPaste
        )
    }

    pub fn draw(&mut self, app: &App) -> io::Result<()> {
        self.terminal.draw(|frame| app.draw(frame)).map(|_| ())
    }

    pub fn copy(&mut self, text: &str) -> io::Result<()> {
        stdout().write_all(write_for_the_clipboard(text).as_bytes())?;
        stdout().flush()
    }

    pub fn measure(&self) -> io::Result<(u16, u16)> {
        size()
    }

    pub fn leave(&mut self) {
        if !std::mem::take(&mut self.is_open) {
            return;
        }
        let _ = execute!(stdout(), DisableMouseCapture);
        let _ = execute!(stdout(), DisableBracketedPaste);
        let _ = execute!(stdout(), LeaveAlternateScreen, Show);
        let _ = stdout().flush();
        let _ = forget_typed_input();
        let _ = disable_raw_mode();
    }
}

impl Drop for LiveScreen {
    fn drop(&mut self) {
        self.leave();
    }
}
