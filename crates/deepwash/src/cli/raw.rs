use std::borrow::Cow;
use std::ffi::OsString;

const END_OF_OPTIONS: &str = "--";
const OPTIONS_WITH_A_VALUE: [&str; 5] = [
    "--select",
    "--exclude",
    "--min-size",
    "--older-than",
    "--name",
];

pub fn list_options(arguments: &[OsString]) -> impl Iterator<Item = Cow<'_, str>> {
    let texts = arguments.iter().map(|argument| argument.to_string_lossy());
    texts.take_while(|text| text != END_OF_OPTIONS)
}

pub fn has_option(arguments: &[OsString], names: &[&str]) -> bool {
    list_options(arguments).any(|text| names.contains(&text.as_ref()))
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
