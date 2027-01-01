use deepwash_core::model::Size;
use deepwash_core::units::format_size;

use crate::out::text::Painter;
use crate::out::words::{AT_LEAST, replace_signs};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Symbols {
    pub is_ascii: bool,
    pub wave: &'static str,
    pub pointer: &'static str,
    pub vertical: &'static str,
    pub horizontal: &'static str,
    pub crossing: &'static str,
    pub branch: &'static str,
    pub ellipsis: &'static str,
    pub crumb: &'static str,
    pub full: &'static str,
    pub empty: &'static str,
    pub at_least: &'static str,
    pub up_and_down: &'static str,
    pub right: &'static str,
    pub spinner: &'static [&'static str],
}

impl Symbols {
    pub fn choose_painter(&self) -> Painter {
        Painter::with_signs(self.at_least)
    }

    pub fn write_size(&self, size: Size) -> String {
        self.choose_painter().write_size(size)
    }

    pub fn write_short_size(&self, size: Size) -> String {
        self.replace_signs(&format_size(size))
    }

    pub fn replace_signs(&self, text: &str) -> String {
        replace_signs(text, self.at_least)
    }

    pub fn unicode() -> Self {
        Self {
            is_ascii: false,
            wave: "≈",
            pointer: "›",
            vertical: "│",
            horizontal: "─",
            crossing: "┼",
            branch: "├",
            ellipsis: "…",
            crumb: "›",
            full: "█",
            empty: "░",
            at_least: AT_LEAST,
            up_and_down: "↑↓",
            right: "→",
            spinner: &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"],
        }
    }

    pub fn ascii() -> Self {
        Self {
            is_ascii: true,
            wave: "~",
            pointer: ">",
            vertical: "|",
            horizontal: "-",
            crossing: "+",
            branch: "+",
            ellipsis: "...",
            crumb: ">",
            full: "#",
            empty: ".",
            at_least: ">=",
            up_and_down: "up/down",
            right: "->",
            spinner: &["|", "/", "-", "\\"],
        }
    }
}
