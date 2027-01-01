use deepwash_core::model::Size;

use crate::out::words::{say_size, write_size};

#[derive(Debug, Clone, Copy)]
pub enum Colour {
    Bold,
    Dim,
    Green,
    Yellow,
    Red,
}

#[derive(Debug, Clone, Copy)]
pub struct Painter {
    is_coloured: bool,
    sign_of_at_least: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct ColourClues {
    pub is_terminal: bool,
    pub understands_colours: bool,
    pub is_refused_by_option: bool,
    pub is_refused_by_environment: bool,
}

impl Painter {
    pub fn plain() -> Self {
        Self {
            is_coloured: false,
            sign_of_at_least: None,
        }
    }

    pub fn with_signs(sign_of_at_least: &'static str) -> Self {
        Self {
            sign_of_at_least: Some(sign_of_at_least),
            ..Self::plain()
        }
    }

    pub fn choose(clues: ColourClues) -> Self {
        Self {
            is_coloured: clues.is_terminal
                && clues.understands_colours
                && !clues.is_refused_by_option
                && !clues.is_refused_by_environment,
            sign_of_at_least: None,
        }
    }

    pub fn write_size(self, size: Size) -> String {
        match self.sign_of_at_least {
            Some(sign) => write_size(size, sign),
            None => say_size(size),
        }
    }

    pub fn paint(self, colour: Colour, text: &str) -> String {
        if !self.is_coloured {
            return text.to_string();
        }
        let code = match colour {
            Colour::Bold => 1,
            Colour::Dim => 2,
            Colour::Green => 32,
            Colour::Yellow => 33,
            Colour::Red => 31,
        };
        format!("\x1b[{code}m{text}\x1b[0m")
    }
}

#[cfg(test)]
mod tests;
