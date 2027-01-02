use std::path::PathBuf;

const ESCAPE: char = '\\';
const QUOTE: char = '"';

pub(super) fn unescape(value: &str) -> String {
    let mut plain = String::with_capacity(value.len());
    let mut letters = value.chars();
    while let Some(letter) = letters.next() {
        if letter != ESCAPE {
            plain.push(letter);
            continue;
        }
        match letters.next() {
            Some('s') => plain.push(' '),
            Some('n') => plain.push('\n'),
            Some('t') => plain.push('\t'),
            Some('r') => plain.push('\r'),
            Some(ESCAPE) => plain.push(ESCAPE),
            Some(other) => plain.extend([ESCAPE, other]),
            None => plain.push(ESCAPE),
        }
    }
    plain
}

pub(super) fn list_full_paths(command: &str) -> Vec<PathBuf> {
    let words = split_words(&unescape(command)).into_iter();
    let full_paths = words.filter(|word| word.starts_with('/'));
    full_paths.map(PathBuf::from).collect()
}

pub(super) fn find_command_name(command: &str) -> Option<String> {
    find_program(command).filter(|program| !program.contains('/'))
}

pub(crate) fn find_program(command: &str) -> Option<String> {
    let first = split_words(&unescape(command)).into_iter().next()?;
    (!first.is_empty()).then_some(first)
}

fn split_words(command: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut is_quoted = false;
    let mut letters = command.chars();
    while let Some(letter) = letters.next() {
        let letter = match letter {
            QUOTE => {
                is_quoted = !is_quoted;
                continue;
            }
            ESCAPE if is_quoted => letters.next().unwrap_or(ESCAPE),
            _ if letter.is_whitespace() && !is_quoted => {
                words.push(String::new());
                continue;
            }
            _ => letter,
        };
        if let Some(word) = words.last_mut() {
            word.push(letter);
        }
    }
    words
}
