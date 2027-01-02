use std::env;

use deepwash_core::config::{Config, ThemeChoice};

use super::palette::{Background, Depth};
use super::{Palette, Symbols, Theme};

#[derive(Debug, Clone, Default)]
pub struct ThemeClues {
    pub is_colour_refused: bool,
    pub terminal: String,
    pub colour_support: String,
    pub foreground_and_background: String,
    pub character_set: String,
    pub is_windows: bool,
}

impl ThemeClues {
    pub fn from_env(is_colour_refused: bool) -> Self {
        let read = |name: &str| {
            let value = env::var_os(name).unwrap_or_default();
            value.to_string_lossy().into_owned()
        };
        let locale = ["LC_ALL", "LC_CTYPE", "LANG"].map(read);
        let mut locale = locale.into_iter().filter(|value| !value.is_empty());
        Self {
            is_colour_refused: is_colour_refused || !read("NO_COLOR").is_empty(),
            terminal: read("TERM"),
            colour_support: read("COLORTERM"),
            foreground_and_background: read("COLORFGBG"),
            character_set: locale.next().unwrap_or_default(),
            is_windows: cfg!(windows),
        }
    }

    pub fn choose_theme(&self, config: &Config) -> Theme {
        let depth = self.choose_depth();
        let background = match config.theme {
            ThemeChoice::Dark => Background::Dark,
            ThemeChoice::Light => Background::Light,
            ThemeChoice::Auto => self.guess_background(),
        };
        Theme {
            palette: Palette::choose(depth, background),
            symbols: if self.shows_unicode() {
                Symbols::unicode()
            } else {
                Symbols::ascii()
            },
            is_animated: depth != Depth::None && !config.reduced_motion,
        }
    }

    fn choose_depth(&self) -> Depth {
        let is_true = |support: &str| ["truecolor", "24bit"].contains(&support);
        if self.is_colour_refused {
            Depth::None
        } else if self.is_windows || is_true(&self.colour_support) {
            Depth::True
        } else if self.terminal.contains("256color") {
            Depth::Indexed
        } else {
            Depth::Sixteen
        }
    }

    fn guess_background(&self) -> Background {
        const LIGHT_COLOURS: [&str; 2] = ["7", "15"];
        let last = self.foreground_and_background.rsplit(';').next();
        match last.unwrap_or_default() {
            "" | "default" => Background::Unknown,
            colour if LIGHT_COLOURS.contains(&colour) => Background::Light,
            _ => Background::Dark,
        }
    }

    fn shows_unicode(&self) -> bool {
        let character_set = self.character_set.to_ascii_lowercase();
        self.is_windows || character_set.contains("utf-8") || character_set.contains("utf8")
    }
}
