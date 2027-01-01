use std::path::PathBuf;

use crate::cli::{Command, Global};
use crate::commands::SearchArguments;
use crate::terminal::TerminalClues;
use crate::tui::message::Screen;

pub struct Opening {
    pub start: Screen,
    pub arguments: SearchArguments,
    pub explored_folder: Option<PathBuf>,
    pub is_colour_refused: bool,
    pub writes_details: bool,
}

impl Opening {
    pub fn choose(
        command: Option<&Command>,
        global: &Global,
        clues: TerminalClues,
    ) -> Option<Self> {
        let wants_text = global.json
            || global.no_tui
            || global.apply
            || global.dry_run
            || global.yes
            || global.no_journal;
        if wants_text || !clues.reads_keys || !clues.shows_a_screen {
            return None;
        }
        let mut arguments = SearchArguments::default();
        let mut explored_folder = None;
        let start = match command {
            None => Screen::Overview,
            Some(Command::Purge(purge)) => {
                arguments.purge = purge.clone();
                Screen::Purge
            }
            Some(Command::Docker(docker)) if !docker.all => {
                arguments.docker = docker.clone();
                Screen::Docker
            }
            Some(Command::Analyze(analyze)) if analyze.depth.is_none() => {
                explored_folder.clone_from(&analyze.path);
                Screen::Analyze
            }
            Some(_) => return None,
        };
        Some(Self {
            start,
            arguments,
            explored_folder,
            is_colour_refused: global.no_color,
            writes_details: global.debug,
        })
    }
}
