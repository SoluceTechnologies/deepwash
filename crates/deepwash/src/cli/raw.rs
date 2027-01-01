use std::borrow::Cow;
use std::ffi::OsString;

const END_OF_OPTIONS: &str = "--";
const OPTIONS_WITH_A_VALUE: [&str; 10] = [
    "--select",
    "--exclude",
    "--min-size",
    "--older-than",
    "--name",
    "--context",
    "--host",
    "--confirm",
    "--stopped-older-than",
    "--cache-older-than",
];

const OLD_LETTERS_WITH_A_VALUE: [char; 2] = ['m', 'n'];

pub fn list_options(arguments: &[OsString]) -> impl Iterator<Item = Cow<'_, str>> {
    let texts = arguments.iter().map(|argument| argument.to_string_lossy());
    texts.take_while(|text| text != END_OF_OPTIONS)
}

pub fn has_option(arguments: &[OsString], name: &str) -> bool {
    list_options(arguments).any(|text| is_option(&text, name))
}

pub fn find_command(arguments: &[OsString]) -> Option<String> {
    let mut texts = list_options(arguments);
    while let Some(text) = texts.next() {
        if OPTIONS_WITH_A_VALUE.contains(&text.as_ref()) {
            texts.next();
        } else if !text.starts_with('-') {
            return Some(text.into_owned());
        }
    }
    None
}

pub fn has_argument_after(arguments: &[OsString], command: &str) -> bool {
    let mut are_options_over = false;
    let mut has_met_the_command = false;
    let mut texts = arguments.iter().map(|argument| argument.to_string_lossy());
    while let Some(text) = texts.next() {
        if are_options_over || !text.starts_with('-') {
            if has_met_the_command {
                return true;
            }
            has_met_the_command = text == command;
        } else if text == END_OF_OPTIONS {
            are_options_over = true;
        } else if OPTIONS_WITH_A_VALUE.contains(&text.as_ref()) || ends_with_an_old_letter(&text) {
            texts.next();
        }
    }
    false
}

fn ends_with_an_old_letter(text: &str) -> bool {
    let letters = text.trim_start_matches('-');
    let first = letters.find(OLD_LETTERS_WITH_A_VALUE);
    !text.starts_with("--") && first.is_some_and(|place| place + 1 == letters.len())
}

pub fn explain_misplaced_option(arguments: &[OsString]) -> Option<String> {
    let mut before_the_command = list_options(arguments).take_while(|text| text.starts_with('-'));
    let option = before_the_command.find_map(|text| {
        let mut options = OPTIONS_WITH_A_VALUE.into_iter();
        options.find(|option| is_option(&text, option))
    })?;
    let command = find_command(arguments);
    let command = command.filter(|name| ["clean", "docker"].contains(&name.as_str()));
    let command = command.as_deref().unwrap_or("purge");
    Some(format!(
        "{option} goes after the command, such as 'deepwash {command} {option} ...'"
    ))
}

pub fn is_option(text: &str, name: &str) -> bool {
    let rest = text.strip_prefix(name);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
}
