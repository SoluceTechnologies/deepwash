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
    #[error("what it would remove could not be asked again, so nothing was removed: {0}")]
    NotAskedAgain(String),
    #[error(
        "{0} now names other packages than the ones that were shown, so nothing was removed. Scan again"
    )]
    NamesOthers(&'static str),
    #[error(
        "{program} also removed {}, which was not shown{failure}. {way_back}",
        .names.join(", ")
    )]
    RemovedMore {
        program: &'static str,
        names: Vec<String>,
        failure: String,
        way_back: String,
    },
    #[error(
        "{program} ended, but what went is not known, because nobody can tell what is still installed: {cause}"
    )]
    NotCompared {
        program: &'static str,
        cause: String,
    },
    #[error(
        "it is still installed: {program} ended without removing it{}, and nothing of it seems to run any more. Maybe its window was closed, or it stopped before its end",
        .code.map_or(String::new(), |code| format!(", with code {code}"))
    )]
    #[cfg(windows)]
    StillInstalled { program: String, code: Option<i32> },
    #[error(
        "{program} was still open when you stopped waiting for it. It goes on without Deepwash, and what it removes is not known"
    )]
    #[cfg(windows)]
    StillOpen { program: String },
    #[error("{0}")]
    #[cfg(windows)]
    Untouched(String),
    #[error("{0} says that it is done, but the application is still installed")]
    StillThere(&'static str),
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
