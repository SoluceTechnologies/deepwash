mod clues;
mod palette;
mod symbols;

pub use clues::ThemeClues;
pub use palette::Palette;
pub use symbols::Symbols;

#[derive(Debug, Clone)]
pub struct Theme {
    pub palette: Palette,
    pub symbols: Symbols,
    pub is_animated: bool,
}

#[cfg(test)]
mod tests;
