use std::time::Duration;

use super::last_words::LastWords;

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
    #[error("{0}")]
    PlaceNotTrusted(String),
    #[error(
        "the account entry of root cannot be read, so its home is not known and nothing is started as root"
    )]
    NoEntryOfRoot,
    #[error(
        "it is a command of a person, and Deepwash runs as root. Deepwash starts the programs of a person only from their own account. Run it there"
    )]
    LeftToItsAccount,
    #[error("{cause}. To do it yourself, run: {command}")]
    NoRights { cause: String, command: String },
    #[error("{0}")]
    EntryLeftWhole(String),
    #[error("{0}")]
    EntryPartlyGone(String),
    #[error("{program} could not be started: {cause}")]
    NotStarted { program: String, cause: String },
    #[error("{program} failed{}{last_words}", describe_code(*.code))]
    Failed {
        program: String,
        code: Option<i32>,
        last_words: LastWords,
    },
    #[error("{program} could not be followed to its end: {cause}. What it removed is not known")]
    Lost { program: String, cause: String },
    #[error(
        "{program} did not end within {} s, so Deepwash waits no longer. It goes on without Deepwash, and what it removes is not known",
        .limit.as_secs()
    )]
    TooSlow { program: String, limit: Duration },
}

fn describe_code(code: Option<i32>) -> String {
    code.map_or(" without a code".into(), |code| {
        format!(" with code {code}")
    })
}
