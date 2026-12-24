use crate::cli::{Command, DockerArgs, Global, PurgeArgs};
use crate::terminal::TerminalClues;
use crate::tui::message::Screen;

#[derive(Debug)]
pub struct Opening {
    pub start: Screen,
    pub purge: PurgeArgs,
    pub docker: DockerArgs,
    pub is_colour_refused: bool,
}

impl Opening {
    pub fn choose(command: &Command, global: &Global, clues: TerminalClues) -> Option<Self> {
        let wants_text = global.json
            || global.no_tui
            || global.apply
            || global.dry_run
            || global.yes
            || global.no_journal
            || global.debug;
        if wants_text || !clues.reads_keys || !clues.shows_a_screen {
            return None;
        }
        let opening = Self {
            start: Screen::Purge,
            purge: PurgeArgs::default(),
            docker: DockerArgs::default(),
            is_colour_refused: global.no_color,
        };
        match command {
            Command::Purge(purge) => Some(Self {
                purge: purge.clone(),
                ..opening
            }),
            Command::Docker(docker) if !docker.all => Some(Self {
                start: Screen::Docker,
                docker: docker.clone(),
                ..opening
            }),
            _ => None,
        }
    }
}
