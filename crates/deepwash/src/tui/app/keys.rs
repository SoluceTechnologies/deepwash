use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::tui::message::Screen;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
    Left,
    Right,
    SwitchFocus,
    Open(Screen),
    Tick,
    TickAll,
    TickNone,
    Enter,
    Yes,
    Filter,
    Sort,
    GroupByProject,
    Keep,
    ScanAgain,
    Messages,
    ShowLargest,
    ShowOldest,
    Reveal,
    CopyPath,
    MoveToTrash,
    Help,
    Back,
    Quit,
    Interrupt,
    Type(char),
    Erase,
}

const FAR: isize = isize::MAX;

impl Action {
    pub fn find_distance(self, page: usize) -> Option<isize> {
        let page = isize::try_from(page.max(1)).unwrap_or(FAR);
        match self {
            Self::Up => Some(-1),
            Self::Down => Some(1),
            Self::PageUp => Some(-page),
            Self::PageDown => Some(page),
            Self::First => Some(-FAR),
            Self::Last => Some(FAR),
            _ => None,
        }
    }

    pub fn needs_the_row_at_the_cursor(self) -> bool {
        matches!(self, Self::Tick | Self::Keep)
    }

    fn may_repeat(self) -> bool {
        self.find_distance(1).is_some() || matches!(self, Self::Type(_) | Self::Erase)
    }
}

pub fn read_key(key: KeyEvent, is_typing: bool) -> Option<Action> {
    let action = match key.code {
        KeyCode::Char(letter) => read_letter(letter, key.modifiers, is_typing)?,
        KeyCode::Up => Action::Up,
        KeyCode::Down => Action::Down,
        KeyCode::Left => Action::Left,
        KeyCode::Right => Action::Right,
        KeyCode::PageUp => Action::PageUp,
        KeyCode::PageDown => Action::PageDown,
        KeyCode::Home => Action::First,
        KeyCode::End => Action::Last,
        KeyCode::Tab | KeyCode::BackTab => Action::SwitchFocus,
        KeyCode::Enter => Action::Enter,
        KeyCode::Esc => Action::Back,
        KeyCode::Backspace => Action::Erase,
        KeyCode::Delete if !is_typing => Action::MoveToTrash,
        _ => return None,
    };
    let counts = match key.kind {
        KeyEventKind::Press => true,
        KeyEventKind::Repeat => action.may_repeat(),
        KeyEventKind::Release => false,
    };
    counts.then_some(action)
}

fn read_letter(letter: char, modifiers: KeyModifiers, is_typing: bool) -> Option<Action> {
    let has_control = modifiers.contains(KeyModifiers::CONTROL);
    let has_alt = modifiers.contains(KeyModifiers::ALT);
    if has_control && !has_alt && letter.eq_ignore_ascii_case(&'c') {
        return Some(Action::Interrupt);
    }
    if has_control != has_alt {
        return None;
    }
    if is_typing {
        return Some(Action::Type(letter));
    }
    Some(match letter {
        'k' => Action::Up,
        'j' => Action::Down,
        'h' => Action::Left,
        'l' => Action::Right,
        ' ' => Action::Tick,
        'a' => Action::TickAll,
        'n' => Action::TickNone,
        'y' => Action::Yes,
        '/' => Action::Filter,
        's' => Action::Sort,
        'g' => Action::GroupByProject,
        'K' => Action::Keep,
        'r' => Action::ScanAgain,
        'm' => Action::Messages,
        '?' => Action::Help,
        'q' => Action::Quit,
        't' => Action::ShowLargest,
        'o' => Action::ShowOldest,
        'v' => Action::Reveal,
        'c' => Action::CopyPath,
        'd' => Action::MoveToTrash,
        '1'..='9' => Action::Open(find_screen_of(letter)?),
        _ => return None,
    })
}

fn find_screen_of(digit: char) -> Option<Screen> {
    let place = usize::try_from(digit.to_digit(10)?).ok()?.checked_sub(1)?;
    Screen::ALL.get(place).copied()
}
