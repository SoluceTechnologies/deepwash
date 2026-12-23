mod windows;

use std::path::Path;

use self::windows::find_windows_problem;
use super::Refusal;
use super::system::System;

pub(super) fn check_spelling(system: System, path: &Path) -> Result<(), Refusal> {
    let text = path.to_string_lossy();
    let path = path.to_path_buf();
    if !is_full_path(system, &text) {
        return Err(Refusal::NotAbsolute { path });
    }
    if split_at_separators(system, &text).any(|name| name == "..") {
        return Err(Refusal::Traversal { path });
    }
    if text.contains(char::is_control) {
        return Err(Refusal::ControlCharacter { path });
    }
    match find_windows_problem(&text).filter(|_| system == System::Windows) {
        Some(problem) => Err(Refusal::AmbiguousName { path, problem }),
        None => Ok(()),
    }
}

pub(super) fn is_full_path(system: System, text: &str) -> bool {
    if system != System::Windows {
        return text.starts_with('/');
    }
    let text = text.replace('/', r"\");
    text.starts_with(r"\\") || starts_with_drive(&text)
}

fn split_at_separators(system: System, text: &str) -> impl Iterator<Item = &str> {
    text.split(move |character| {
        character == '/' || (character == '\\' && system == System::Windows)
    })
}

fn starts_with_drive(text: &str) -> bool {
    matches!(text.as_bytes(), [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic())
}
