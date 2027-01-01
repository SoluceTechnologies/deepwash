use crate::safety::System;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuleError {
    #[error("{file} is not valid TOML. Correct it.\n{message}")]
    InvalidSyntax { file: String, message: String },
    #[error(
        "{file}: '{key}' is not a list of rules. Write each rule below its own [[rule]], and nothing outside them"
    )]
    NotARule { file: String, key: String },
    #[error("{file} holds no rule. Write one below [[rule]], or remove the file")]
    NoRule { file: String },
    #[error(
        "{file}, rule '{id}': {first_file} already holds a rule with this id. Choose another one"
    )]
    RepeatedId {
        file: String,
        id: String,
        first_file: String,
    },
    #[error("{file}, rule {rule}: {problem}")]
    Refused {
        file: String,
        rule: String,
        problem: RuleProblem,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuleProblem {
    #[error("{0}. Add, rename or correct this key")]
    WrongKey(String),
    #[error(
        "'{0}' is not an id. Write lowercase words and digits joined by dashes, such as 'npm-cache'"
    )]
    WrongId(String),
    #[error(
        "'{0}' is not a source. Write 'https://' and the page of the documentation, or 'observed: PROGRAM VERSION, SYSTEM, DATE', such as 'observed: Slack 4.41, Linux, 2027-01-10'"
    )]
    WrongSource(String),
    #[error("'{0}' is empty. Write the text that a person will read")]
    EmptyText(&'static str),
    #[error(
        "its risk is not 'safe' and it has no caution. Write in 'caution' why it is not ticked: a person will read it"
    )]
    NoCaution,
    #[error("Deepwash knows no owner command yet. Remove 'owner', and write paths")]
    OwnerCommand,
    #[error(
        "it names no path. Write one at least for each system that it lists, in paths.linux, paths.macos or paths.windows"
    )]
    NoPath,
    #[error("the path '{path}' {problem}")]
    WrongPath { path: String, problem: PathProblem },
    #[error(
        "'{name}' in '{key}' is not a plain name. Write one whole name, without separator and without '*'"
    )]
    NotAName { key: &'static str, name: String },
    #[error(
        "'{0}' needs paths that end with '/*', and only such paths. Write the others in another rule"
    )]
    NoMatchToKeep(&'static str),
    #[error("'{0}' names no system. Write linux, macos or windows in it, or remove it")]
    NoSystem(&'static str),
    #[error("'{path}' in '{key}' holds '*', but it must name one place. Write it without '*'")]
    SeveralPlaces { key: &'static str, path: String },
    #[error(
        "'{0}' is not the name of a variable. Write letters, digits and '_' only, without '$' or '%'"
    )]
    WrongVariable(String),
    #[error(
        "'{0}' in 'moved_by.replaces' begins no path of the rule for that system. Write the folder that the variable replaces, as in the path"
    )]
    ReplacesNothing(String),
    #[error(
        "its variable can move the whole path '{0}' to any folder, so the rule needs 'proof'. Write there the names of files that only this tool writes in that folder"
    )]
    NoProof(String),
    #[error("the place of an elevated rule cannot be moved by a variable. Remove 'moved_by'")]
    ElevatedMove,
    #[error(
        "'{0}' in 'versions.current' is the link of a version, but the rule has no path for that system. Add the path, or remove this link"
    )]
    CurrentWithoutPath(String),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathProblem {
    #[error("starts at no known place. Start it with {}", list_starts(*.system, *.is_elevated))]
    UnknownStart { system: System, is_elevated: bool },
    #[error(
        "holds '{0}', which is not a plain name. Write every folder in full, with one '/' between them, and '*' only instead of a whole name"
    )]
    NotAName(String),
    #[error("has a '*' before the first name. Name the folder of the program first")]
    WildcardFirst,
    #[error("names too few folders. Name two at least before what it takes, such as '{0}'")]
    TooFewNames(&'static str),
    #[error("takes '{0}', a folder that programs share. Name the folder of one program below it")]
    SharedFolder(&'static str),
    #[error("leads to a folder that Windows names by a variable. Start it with '{0}'")]
    OtherSpelling(&'static str),
}

fn list_starts(system: System, is_elevated: bool) -> &'static str {
    match (system, is_elevated) {
        (System::Windows, false) => "'%LOCALAPPDATA%/', '%APPDATA%/' or '~/'",
        (System::Windows, true) => "'%SystemRoot%/', because the rule is elevated",
        (_, false) => "'~/'",
        (_, true) => "'/', because the rule is elevated",
    }
}
