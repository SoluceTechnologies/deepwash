use super::elevated_places::describe_elevated_places;
use super::path_reach::describe_folders_accepted_below_library;
use crate::safety::System;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuleError {
    #[error("{file} is not valid TOML. Correct it.\n{message}")]
    InvalidSyntax { file: String, message: String },
    #[error(
        "{file}: '{key}' is not a list of rules. Write each rule below its own [[rule]], a template below [[template]], an application below [[application]], and nothing outside them"
    )]
    NotARule { file: String, key: String },
    #[error(
        "{file} holds no rule. Write one below [[rule]] or [[application]], or a template below [[template]], or remove the file"
    )]
    NoRule { file: String },
    #[error("{file}, {entry}: {first_file} already holds the {first_entry}. Choose another id")]
    RepeatedId {
        file: String,
        entry: String,
        first_entry: String,
        first_file: String,
    },
    #[error(
        "{file}, {entry}: the path '{path}' is already in the {first_entry} of {first_file}. Remove it from one of them"
    )]
    RepeatedPath {
        file: String,
        entry: String,
        path: String,
        first_entry: String,
        first_file: String,
    },
    #[error("{file}, {entry}: {problem}")]
    Refused {
        file: String,
        entry: String,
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
    #[error("'source' names no source. Write one text at least")]
    NoSource,
    #[error("the source '{0}' stands twice. Write it once")]
    RepeatedSource(String),
    #[error("'{0}' is empty. Write the text that a person will read")]
    EmptyText(&'static str),
    #[error(
        "its risk is not 'safe' and it has no caution. Write in 'caution' why it is not ticked: a person will read it"
    )]
    NoCaution,
    #[error(
        "'{0}' is not an owner command. Write the name of a row of exec/owner/table.rs, such as 'uv-cache-clean'"
    )]
    UnknownOwner(String),
    #[error("an elevated rule has no owner command. Remove 'owner' or 'elevated'")]
    ElevatedOwner,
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
        "'{0}' in 'unless_it_holds' is not the beginning of a name. Write its first letters, without separator and without '*'"
    )]
    NotABeginning(String),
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
        "its variable can lead the path '{0}' to any folder, where files of a person may stand. Name below what the variable replaces a folder that only this tool makes, or remove 'moved_by'"
    )]
    MovesAnyFolder(String),
    #[error(
        "'proof' has no effect, because no variable moves the place. Remove it, or write 'moved_by'"
    )]
    ProofWithoutMove,
    #[error(
        "the paths '{path}' and '{other}' can reach the same folder, so one could take what the other leaves. Write one of them, or two paths that never meet"
    )]
    PathsThatMeet { path: String, other: String },
    #[error(
        "the path '{0}' holds more than one '*', and the rule has 'keep'. Write one '*', at its end"
    )]
    SeveralWildcards(String),
    #[error("the place of an elevated rule cannot be moved by a variable. Remove 'moved_by'")]
    ElevatedMove,
    #[error(
        "'{0}' in 'versions.current' is the link of a version, but the rule has no path for that system. Add the path, or remove this link"
    )]
    CurrentWithoutPath(String),
    #[error("no file holds the template '{0}'. Write the 'id' of a [[template]]")]
    UnknownTemplate(String),
    #[error("a file already holds a template with this id. Choose another one")]
    RepeatedTemplate,
    #[error("'{0}' names no cache folder. Write one at least")]
    NoCacheFolder(&'static str),
    #[error("the cache folder '{0}' stands twice. Write it once")]
    RepeatedCacheFolder(String),
    #[error(
        "'{0}' is not a cache folder that a template may name. Write a name of the list in rules/cache_names.rs, alone or after '*/'"
    )]
    NotACacheFolder(String),
    #[error(
        "'{path}' holds '{name}', which may hold sessions, settings or unsaved files. Name another folder"
    )]
    MayHoldData { path: String, name: &'static str },
    #[error(
        "'{0}' names no folder. Write one at least for each system that it lists, such as '{0}.linux'"
    )]
    NoFolder(&'static str),
    #[error("the folder '{0}' ends with '*'. Name the folder of one application")]
    FolderWithoutName(String),
    #[error(
        "'{key}' has no effect, because the template '{template}' names no folder below it. Remove it"
    )]
    NothingBelow { key: &'static str, template: String },
    #[error(
        "the folder '{folder}' holds '*', but the template '{template}' takes each folder inside it as a profile. Name the one folder that holds the profiles"
    )]
    SeveralFoldersOfProfiles { folder: String, template: String },
    #[error(
        "'cache_root.{key}' stands without 'user_data.{key}'. Write the folder that holds the profiles too",
        key = name_key(*.0)
    )]
    NoUserData(System),
    #[error(
        "'user_data' and 'cache_root' both name the folder '{0}'. Remove it from 'cache_root': the caches in the profiles are already in 'user_data'"
    )]
    SameFolder(String),
    #[error("'skip_if_running' names the program '{0}'. Write it without '.exe'")]
    ProgramWithExe(String),
    #[error(
        "'skip_if_running' names no program. Write the name of the application, whose caches stay while it runs"
    )]
    NoProgram,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathProblem {
    #[error("starts at no known place. Start it with {}", list_starts(*.0))]
    UnknownStart(System),
    #[error("{}", describe_elevated_places(*.0))]
    OutsideElevatedPlaces(System),
    #[error(
        "holds '{0}', which is not a plain name. Write every folder in full, in printable ASCII, with one '/' between them, and '*' only instead of a whole name"
    )]
    NotAName(String),
    #[error("has a '*' before the first name. Name the folder of the program first")]
    WildcardFirst,
    #[error(
        "starts with '{0}', which may belong to the person. Below '~/', start with a hidden folder, 'go', 'snap', 'Library' on macOS or 'AppData' on Windows"
    )]
    FolderOfThePerson(String),
    #[error(
        "names 'Library/{0}', which may hold more than what a program can make again. Accepted are {folders}",
        folders = describe_folders_accepted_below_library()
    )]
    ClosedFolderOfLibrary(String),
    #[error("names too few folders. Name two at least below '~/', such as '~/.tool/cache'")]
    TooFewNames,
    #[error(
        "reaches '{0}', a folder that programs share. Name the folder of one program below it, before any '*'"
    )]
    SharedFolder(&'static str),
    #[error("leads to a folder that Windows names by a variable. Start it with '{0}'")]
    OtherSpelling(&'static str),
}

fn name_key(system: System) -> &'static str {
    match system {
        System::Linux => "linux",
        System::MacOs => "macos",
        System::Windows => "windows",
    }
}

fn list_starts(system: System) -> &'static str {
    match system {
        System::Windows => "'%LOCALAPPDATA%/', '%APPDATA%/' or '~/'",
        System::Linux | System::MacOs => "'~/'",
    }
}
