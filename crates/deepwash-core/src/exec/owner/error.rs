use std::time::Duration;

use crate::sanitize::clean_text;

const MOST_LINES: usize = 5;
const MOST_LETTERS: usize = 500;

#[derive(Debug, thiserror::Error)]
pub enum RightsError {
    #[error("sudo was not found, or other accounts may change it")]
    NoSudo,
    #[error("sudo could not be started: {0}")]
    NotStarted(String),
    #[error("sudo gave no right of the administrator")]
    Refused,
    #[error("the question of sudo was stopped")]
    Interrupted,
}

#[derive(Debug, thiserror::Error)]
pub enum OwnerError {
    #[error("{0} went through the wrong check. This is a defect in Deepwash, please report it")]
    WrongTarget(String),
    #[error("its command is no longer the one that was shown. Scan again")]
    Changed,
    #[error(
        "another account can change {0} or a folder on its way, so it was not started as the administrator"
    )]
    NotTrusted(String),
    #[error("{cause}. To do it yourself, run: {command}")]
    NoRights { cause: String, command: String },
    #[error("{program} could not be started: {cause}")]
    NotStarted { program: String, cause: String },
    #[error("{program} failed{}{}", describe_code(*.code), describe_end(.last_lines))]
    Failed {
        program: String,
        code: Option<i32>,
        last_lines: String,
    },
    #[error("{program} could not be followed to its end: {cause}. What it removed is not known")]
    Lost { program: String, cause: String },
    #[error(
        "{program} did not end within {} s, so Deepwash waits no longer. It goes on without Deepwash, and what it removes is not known",
        .limit.as_secs()
    )]
    TooSlow { program: String, limit: Duration },
}

impl OwnerError {
    pub(in crate::exec) fn from_end(
        program: &str,
        code: Option<i32>,
        output: &str,
        message: &str,
    ) -> Self {
        let text = if message.trim().is_empty() {
            output
        } else {
            message
        };
        Self::Failed {
            program: program.to_string(),
            code,
            last_lines: cut_to_the_last_lines(text),
        }
    }
}

pub(super) fn cut_to_the_last_lines(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let mut last: Vec<&str> = lines.rev().take(MOST_LINES).collect();
    last.reverse();
    let text = clean_text(last.join(" / ").as_ref());
    let too_many = text.chars().count().saturating_sub(MOST_LETTERS);
    text.chars().skip(too_many).collect()
}

fn describe_code(code: Option<i32>) -> String {
    code.map_or(" without a code".into(), |code| {
        format!(" with code {code}")
    })
}

fn describe_end(last_lines: &str) -> String {
    if last_lines.is_empty() {
        return String::new();
    }
    format!(". Its last words: {last_lines}")
}
