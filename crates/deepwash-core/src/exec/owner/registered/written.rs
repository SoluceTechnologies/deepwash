use crate::applications::{RegistryKey, RegistryView, is_product_code};

const QUOTE: char = '"';
const SEPARATOR: char = '\\';
const MARK_OF_A_VARIABLE: char = '%';
const PROGRAM: &str = ".exe";
const INSTALLER_OF_WINDOWS: &str = "msiexec.exe";
const FOLDERS_OF_THE_INSTALLER: [&str; 2] = ["System32", "SysWOW64"];
const REMOVES_A_PRODUCT: &str = "/x";
const INTERPRETERS: [&str; 9] = [
    "cmd.exe",
    "cscript.exe",
    "forfiles.exe",
    "mshta.exe",
    "powershell.exe",
    "pwsh.exe",
    "regsvr32.exe",
    "rundll32.exe",
    "wscript.exe",
];

pub(in crate::exec::owner) struct Surroundings<'a> {
    pub is_elevated: bool,
    pub windows: String,
    pub temporary: Vec<String>,
    pub programs: Vec<String>,
    pub find_real_file: &'a dyn Fn(&str) -> Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::exec::owner) enum Uninstaller {
    Product(String),
    Program { file: String, arguments: String },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(in crate::exec::owner) enum NotAccepted {
    #[error(
        "any program of this account can change its uninstaller, so it is not started as the administrator. Open an ordinary terminal: Windows asks for the rights by itself"
    )]
    OpenToTheAccount,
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
    #[error("its uninstaller is '{0}', which runs whatever it is told to")]
    Interpreter(String),
    #[error("its uninstaller gives Windows Installer something else than the code of this product")]
    AnotherUseOfTheInstaller,
}

pub(in crate::exec::owner) fn read_uninstaller(
    key: &RegistryKey,
    is_product: bool,
    text: &str,
    around: &Surroundings,
) -> Result<Uninstaller, NotAccepted> {
    if around.is_elevated && key.view == RegistryView::User {
        return Err(NotAccepted::OpenToTheAccount);
    }
    if is_product && is_product_code(&key.name) {
        return Ok(Uninstaller::Product(key.name.clone()));
    }
    let text = text.trim();
    if text.contains(char::is_control) {
        return Err(NotAccepted::NoFullPath);
    }
    if let Some(given) = find_what_the_installer_gets(text, around) {
        let product = read_product(given).filter(|product| *product == key.name);
        let product = product.ok_or(NotAccepted::AnotherUseOfTheInstaller)?;
        return Ok(Uninstaller::Product(product.to_string()));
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
    let mut names = spellings
        .iter()
        .filter_map(|path| path.rsplit(SEPARATOR).next());
    if let Some(name) = names.find(|name| is_interpreter(name)) {
        return Err(NotAccepted::Interpreter(name.to_string()));
    }
    let of_the_administrator = [
        around.programs.as_slice(),
        std::slice::from_ref(&around.windows),
    ]
    .concat();
    let is_open = !of_the_administrator
        .iter()
        .any(|folder| is_below(&real, folder));
    if around.is_elevated && is_open {
        return Err(NotAccepted::OpenToTheAccount);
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

fn is_interpreter(name: &str) -> bool {
    INTERPRETERS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(name))
}

fn is_below(path: &str, folder: &str) -> bool {
    let folder = folder.trim_end_matches(SEPARATOR).to_lowercase();
    let rest = path.to_lowercase();
    let rest = rest.strip_prefix(&folder);
    !folder.is_empty() && rest.is_some_and(|rest| rest.starts_with(SEPARATOR))
}
