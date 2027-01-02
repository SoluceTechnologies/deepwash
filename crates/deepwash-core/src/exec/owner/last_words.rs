use std::fmt::{self, Display, Formatter};

use super::command_line::name_variables;
use crate::model::PassedOn;
use crate::sanitize::clean_text;

const MOST_LINES: usize = 5;
const MOST_LETTERS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastWords {
    Known(String),
    MayRepeat(String),
    NotKept,
}

impl LastWords {
    pub fn read(message: Option<&str>, output: Option<&str>, passed_on: &[PassedOn]) -> Self {
        let mut texts = [message, output].into_iter().flatten().map(cut);
        match texts.find(|text| !text.is_empty()) {
            Some(_) if !passed_on.is_empty() => Self::MayRepeat(name_variables(passed_on)),
            Some(text) => Self::Known(text),
            None if message.is_none() || output.is_none() => Self::NotKept,
            None => Self::Known(String::new()),
        }
    }
}

impl Display for LastWords {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        match self {
            Self::Known(text) if text.is_empty() => Ok(()),
            Self::Known(text) => write!(formatter, ". Its last words: {text}"),
            Self::MayRepeat(names) => write!(
                formatter,
                ". Its last words are not shown, because they may repeat the value of {names}. Run the command yourself to read them"
            ),
            Self::NotKept => formatter.write_str(
                ". Its last words are not known, because there was no room to keep them",
            ),
        }
    }
}

pub(super) fn cut(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let mut last: Vec<&str> = lines.rev().take(MOST_LINES).collect();
    last.reverse();
    let text = clean_text(last.join(" / ").as_ref());
    let too_many = text.chars().count().saturating_sub(MOST_LETTERS);
    text.chars().skip(too_many).collect()
}
