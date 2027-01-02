use crate::applications::{RegistryKey, RegistryView, is_product_code};
use crate::sanitize::clean_text;

const QUOTE: char = '"';
const SEPARATOR: char = '\\';
const MARK_OF_A_VARIABLE: char = '%';
const PROGRAM: &str = ".exe";
const INSTALLER_OF_WINDOWS: &str = "msiexec.exe";
const FOLDERS_OF_THE_INSTALLER: [&str; 2] = ["System32", "SysWOW64"];
const REMOVES_A_PRODUCT: &str = "/x";
const ENTRY_OF_THE_ACCOUNT: &str = "its entry in the registry belongs to this account, so any program of the account could have changed it";
const OUTSIDE_PROGRAM_FILES: &str =
    "it is outside 'Program Files', so a program of this account could have changed it";
const WRITTEN_IN_ANOTHER_WAY: &str = "its path leads to 'Program Files' but is written in another way, such as with a short name, and Deepwash accepts only the full one";

pub(in crate::exec::owner) struct Surroundings<'a> {
    pub is_elevated: bool,
    pub windows: String,
    pub temporary: Vec<String>,
    pub find_real_file: &'a dyn Fn(&str) -> Option<String>,
    pub find_product_name: &'a dyn Fn(&str) -> Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::exec::owner) enum Uninstaller {
    Product(String),
    Program { file: String, arguments: String },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(in crate::exec::owner) enum NotAccepted {
    #[error(
        "this terminal has the rights of the administrator, and nothing that the registry names is started with them. Open an ordinary terminal: Windows asks for the rights by itself"
    )]
    NotAsTheAdministrator,
    #[error("its uninstaller is not written as a full path to a program")]
    NoFullPath,
    #[error("its uninstaller holds a variable, and Deepwash does not guess its value")]
    HoldsAVariable,
    #[error("its uninstaller '{0}' is not there")]
    Missing(String),
    #[error(
        "its uninstaller is written without quotes, and both '{0}' and '{1}' fit, so nobody can tell which one is meant"
    )]
    TwoPrograms(String, String),
    #[error("its uninstaller '{0}' is in a temporary folder, where any program can put a file")]
    Temporary(String),
    #[error("its uninstaller is '{0}', a program of Windows that does whatever it is told to")]
    PartOfWindows(String),
    #[error("Windows Installer does not know this product")]
    UnknownProduct,
    #[error("Windows Installer knows this product under another name, '{0}'")]
    AnotherProduct(String),
    #[error("its uninstaller gives Windows Installer something else than the code of this product")]
    AnotherUseOfTheInstaller,
}

#[derive(Clone, Copy)]
pub(in crate::exec::owner) struct Entry<'a> {
    pub key: &'a RegistryKey,
    pub name: &'a str,
    pub is_product: bool,
    pub text: &'a str,
}

pub(in crate::exec::owner) fn read_uninstaller(
    entry: Entry,
    around: &Surroundings,
) -> Result<Uninstaller, NotAccepted> {
    let key = entry.key;
    if around.is_elevated {
        return Err(NotAccepted::NotAsTheAdministrator);
    }
    if entry.is_product && is_product_code(&key.name) {
        return accept_product(entry, around);
    }
    let text = entry.text.trim();
    if text.contains(char::is_control) {
        return Err(NotAccepted::NoFullPath);
    }
    if let Some(given) = find_what_the_installer_gets(text, around) {
        let product = read_product(given).filter(|product| *product == key.name);
        product.ok_or(NotAccepted::AnotherUseOfTheInstaller)?;
        return accept_product(entry, around);
    }
    if text.contains(MARK_OF_A_VARIABLE) {
        return Err(NotAccepted::HoldsAVariable);
    }
    let (file, arguments) = split(text, around)?;
    check_program(file, around)?;
    Ok(Uninstaller::Program {
        file: file.to_string(),
        arguments: arguments.trim().to_string(),
    })
}

fn accept_product(entry: Entry, around: &Surroundings) -> Result<Uninstaller, NotAccepted> {
    let code = &entry.key.name;
    let known = (around.find_product_name)(code).ok_or(NotAccepted::UnknownProduct)?;
    let known = clean_text(known.trim().as_ref());
    if known != entry.name {
        return Err(NotAccepted::AnotherProduct(known));
    }
    Ok(Uninstaller::Product(code.clone()))
}

pub(in crate::exec::owner) fn object_to_the_rights(
    view: RegistryView,
    [typed, real]: [&str; 2],
    programs: &[String],
) -> Option<&'static str> {
    let is_held = |path: &str| programs.iter().any(|folder| is_below(path, folder));
    match view {
        RegistryView::User => Some(ENTRY_OF_THE_ACCOUNT),
        _ if !is_held(real) => Some(OUTSIDE_PROGRAM_FILES),
        _ if !is_held(typed) => Some(WRITTEN_IN_ANOTHER_WAY),
        _ => None,
    }
}

fn find_what_the_installer_gets<'text>(
    text: &'text str,
    around: &Surroundings,
) -> Option<&'text str> {
    let (program, given) = match text.strip_prefix(QUOTE) {
        Some(quoted) => quoted.split_once(QUOTE)?,
        None => text.split_once(' ').unwrap_or((text, "")),
    };
    let folders = FOLDERS_OF_THE_INSTALLER.iter();
    let mut places = folders.map(|folder| {
        let windows = around.windows.trim_end_matches(SEPARATOR);
        [windows, folder, INSTALLER_OF_WINDOWS].join("\\")
    });
    let without_ending = INSTALLER_OF_WINDOWS.trim_end_matches(PROGRAM);
    let is_the_installer = program.eq_ignore_ascii_case(INSTALLER_OF_WINDOWS)
        || program.eq_ignore_ascii_case(without_ending)
        || places.any(|place| place.eq_ignore_ascii_case(program));
    is_the_installer.then_some(given.trim())
}

fn read_product(given: &str) -> Option<&str> {
    let option = given.get(..REMOVES_A_PRODUCT.len())?;
    let product = given[REMOVES_A_PRODUCT.len()..].trim_start();
    (option.eq_ignore_ascii_case(REMOVES_A_PRODUCT) && is_product_code(product)).then_some(product)
}

fn split<'text>(
    text: &'text str,
    around: &Surroundings,
) -> Result<(&'text str, &'text str), NotAccepted> {
    if let Some(quoted) = text.strip_prefix(QUOTE) {
        let (file, arguments) = quoted.split_once(QUOTE).ok_or(NotAccepted::NoFullPath)?;
        let is_apart = arguments.is_empty() || arguments.starts_with(' ');
        return is_apart
            .then_some((file, arguments))
            .ok_or(NotAccepted::NoFullPath);
    }
    if !starts_on_a_disk(text) {
        return Err(NotAccepted::NoFullPath);
    }
    let spaces = text.match_indices(' ').map(|(position, _)| position);
    let ends: Vec<usize> = spaces.chain([text.len()]).collect();
    let mut written = ends.iter().map(|end| &text[..*end]);
    let named = written.find(|written| is_program(written));
    let fitting = ends.iter().filter_map(|end| {
        let written = &text[..*end];
        let file = if is_program(written) {
            written.to_string()
        } else {
            format!("{written}{PROGRAM}")
        };
        (around.find_real_file)(&file)?;
        Some((*end, file))
    });
    let fitting: Vec<(usize, String)> = fitting.collect();
    match &fitting[..] {
        [] => Err(named.map_or(NotAccepted::NoFullPath, |file| {
            NotAccepted::Missing(file.to_string())
        })),
        [(end, _)] if is_program(&text[..*end]) => Ok(text.split_at(*end)),
        [_] => Err(NotAccepted::NoFullPath),
        [(_, first), (_, second), ..] => {
            Err(NotAccepted::TwoPrograms(first.clone(), second.clone()))
        }
    }
}

fn check_program(file: &str, around: &Surroundings) -> Result<(), NotAccepted> {
    if !is_full_path(file) || !is_program(file) {
        return Err(NotAccepted::NoFullPath);
    }
    let real = (around.find_real_file)(file);
    let real = real.ok_or_else(|| NotAccepted::Missing(file.to_string()))?;
    let spellings = [file, real.as_str()];
    let is_in = |folders: &[String]| {
        let mut pairs = folders
            .iter()
            .flat_map(|folder| spellings.iter().map(move |path| (folder, path)));
        pairs.any(|(folder, path)| is_below(path, folder))
    };
    if is_in(&around.temporary) {
        return Err(NotAccepted::Temporary(file.to_string()));
    }
    if is_in(std::slice::from_ref(&around.windows)) {
        return Err(NotAccepted::PartOfWindows(file.to_string()));
    }
    Ok(())
}

fn starts_on_a_disk(path: &str) -> bool {
    matches!(path.as_bytes(), [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic())
}

fn is_full_path(path: &str) -> bool {
    starts_on_a_disk(path)
        && !path[2..].contains([':', '/', QUOTE])
        && !path.split(SEPARATOR).any(|name| name == "..")
}

fn is_program(path: &str) -> bool {
    let start = path.len().checked_sub(PROGRAM.len());
    let ending = start.and_then(|start| path.get(start..));
    ending.is_some_and(|ending| ending.eq_ignore_ascii_case(PROGRAM))
}

fn is_below(path: &str, folder: &str) -> bool {
    let folder = folder.trim_end_matches(SEPARATOR).to_lowercase();
    let rest = path.to_lowercase();
    let rest = rest.strip_prefix(&folder);
    !folder.is_empty() && rest.is_some_and(|rest| rest.starts_with(SEPARATOR))
}
