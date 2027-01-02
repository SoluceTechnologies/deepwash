use std::borrow::Cow;
use std::ffi::OsString;

use clap::CommandFactory;

use super::Cli;

const END_OF_OPTIONS: &str = "--";
const OPTIONS_WITH_A_VALUE: [&str; 12] = [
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
    "--depth",
    "--interval",
];

const VERBS_OF_RULES: [&str; 3] = ["list", "explain", "help"];
const OLD_LETTERS_WITH_A_VALUE: [char; 2] = ['m', 'n'];

pub fn list_options(arguments: &[OsString]) -> impl Iterator<Item = Cow<'_, str>> {
    let texts = arguments.iter().map(|argument| argument.to_string_lossy());
    texts.take_while(|text| text != END_OF_OPTIONS)
}

pub fn has_option(arguments: &[OsString], name: &str) -> bool {
    list_options(arguments).any(|text| is_option(&text, name))
}

pub fn list_positional(arguments: &[OsString]) -> Vec<String> {
    let mut found = Vec::new();
    let mut are_options_over = false;
    let mut texts = arguments.iter().map(|argument| argument.to_string_lossy());
    while let Some(text) = texts.next() {
        if are_options_over || !text.starts_with('-') {
            found.push(text.into_owned());
        } else if text == END_OF_OPTIONS {
            are_options_over = true;
        } else if OPTIONS_WITH_A_VALUE.contains(&text.as_ref()) || ends_with_an_old_letter(&text) {
            texts.next();
        }
    }
    found
}

pub fn find_command(arguments: &[OsString]) -> Option<String> {
    list_positional(arguments).into_iter().next()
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
    let whole = Cli::command();
    let takes_it = |name: &str| {
        let found = whole.find_subcommand(name);
        let mut known = found.into_iter().flat_map(clap::Command::get_arguments);
        known.any(|known| known.get_long() == option.strip_prefix("--"))
    };
    let named = find_command(arguments).into_iter();
    let usual = ["purge", "docker", "analyze", "status"].map(String::from);
    let command = named.chain(usual).find(|name| takes_it(name))?;
    Some(format!(
        "{option} goes after the command, such as 'deepwash {command} {option} ...'"
    ))
}

pub fn explain_missing_verb(arguments: &[OsString]) -> Option<String> {
    let positional = list_positional(arguments);
    let [command, word, others @ ..] = positional.as_slice() else {
        return None;
    };
    if command != "rules" || VERBS_OF_RULES.contains(&word.as_str()) {
        return None;
    }
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
    let is_an_id = others.is_empty() && !word.is_empty() && word.chars().all(is_plain);
    let id = if is_an_id { word } else { "ID" };
    Some(format!(
        "'deepwash rules' only lists. To read about one rule, run 'deepwash rules explain {id}'"
    ))
}

pub fn explain_word_after_touchid(arguments: &[OsString]) -> Option<String> {
    let positional = list_positional(arguments);
    let is_followed = positional.len() > 1 && positional[0] == "touchid";
    is_followed.then(|| {
        "'deepwash touchid' changes nothing: it says whether sudo asks for Touch ID, and how to switch it yourself. Run it without another word".into()
    })
}

pub fn is_option(text: &str, name: &str) -> bool {
    let rest = text.strip_prefix(name);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
}
