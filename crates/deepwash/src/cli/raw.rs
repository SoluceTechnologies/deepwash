use std::borrow::Cow;
use std::ffi::OsString;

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

pub fn explain_misplaced_option(arguments: &[OsString]) -> Option<String> {
    let mut before_the_command = list_options(arguments).take_while(|text| text.starts_with('-'));
    let option = before_the_command.find_map(|text| {
        let mut options = OPTIONS_WITH_A_VALUE.into_iter();
        options.find(|option| is_option(&text, option))
    })?;
    let command = match find_command(arguments).as_deref() {
        _ if option == "--depth" => "analyze",
        _ if option == "--interval" => "status",
        Some("docker") => "docker",
        _ => "purge",
    };
    Some(format!(
        "{option} goes after the command, such as 'deepwash {command} {option} ...'"
    ))
}

pub fn is_option(text: &str, name: &str) -> bool {
    let rest = text.strip_prefix(name);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
}
