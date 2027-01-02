use std::io;
use std::path::PathBuf;

use super::shared::SharedProducts;
use crate::applications::fields::clean_field;
use crate::applications::names::is_product_code;
use crate::applications::{
    Application, Identifier, Installed, Locked, Marking, RegistryKey, RegistryView, Source,
};
use crate::model::Size;
use crate::platform::{RegistrySubkey, read_registry};
use crate::sanitize::clean_text;

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const VALUES: [&str; 10] = [
    "DisplayName",
    "DisplayVersion",
    "EstimatedSize",
    "InstallLocation",
    "NoRemove",
    "ParentKeyName",
    "Publisher",
    "SystemComponent",
    "UninstallString",
    "WindowsInstaller",
];
const VIEWS: [RegistryView; 3] = [
    RegistryView::Machine64,
    RegistryView::Machine32,
    RegistryView::User,
];
const SYSTEM_COMPONENT: &str = "its maker calls it a part of the system";
const NOT_REMOVABLE: &str = "its maker does not let a person remove it";
const SHARED: &str = "other programs say that they need it";
const BYTES_IN_THE_UNIT_OF_SIZES: u64 = 1_024;
const YES: u32 = 1;

type Subkeys = io::Result<Vec<RegistrySubkey>>;

pub(super) fn list() -> Installed {
    list_with(
        &|view| read_registry(view, UNINSTALL, &VALUES),
        SharedProducts::read(),
    )
}

pub(super) fn list_with(
    read: &dyn Fn(RegistryView) -> Subkeys,
    shared: io::Result<SharedProducts>,
) -> Installed {
    let mut installed = Installed::default();
    if let Err(error) = &shared {
        let why = format!("The list of shared programs in the registry failed: {error}");
        installed.add_problem(Source::Registered, why);
    }
    let shared = shared.ok();
    for view in VIEWS {
        match read(view) {
            Ok(subkeys) => installed.merge(describe_registered(view, subkeys, shared.as_ref())),
            Err(error) => {
                let why = format!("The list of uninstallers in the registry failed: {error}");
                installed.add_problem(Source::Registered, why);
            }
        }
    }
    installed
}

pub(super) fn describe_registered(
    view: RegistryView,
    subkeys: Vec<RegistrySubkey>,
    shared: Option<&SharedProducts>,
) -> Installed {
    let mut installed = Installed::default();
    for subkey in subkeys {
        if let Some(problem) = &subkey.problem {
            let shown = clean_text(subkey.name.as_ref());
            let why = format!("The registry key '{shown}' cannot be read: {problem}");
            installed.add_problem(Source::Registered, why);
            continue;
        }
        let is_part_of_another = subkey.find_text("ParentKeyName").is_some();
        let is_hidden = subkey.find_number("SystemComponent") == Some(YES);
        let has_name = subkey
            .find_text("DisplayName")
            .and_then(clean_field)
            .is_some();
        let application = Application {
            marking: read_marking(&subkey, shared),
            ..describe(view, &subkey)
        };
        if has_name && !is_hidden && !is_part_of_another {
            installed.applications.push(application);
        } else {
            installed.others.push(application);
        }
    }
    installed
}

#[cfg(windows)]
pub(crate) fn find_registered(key: &RegistryKey) -> io::Result<Option<Application>> {
    let subkeys = read_registry(key.view, UNINSTALL, &VALUES)?;
    let found = subkeys.into_iter().find(|subkey| subkey.name == key.name);
    let readable = found.filter(|subkey| subkey.problem.is_none());
    Ok(readable.map(|subkey| describe(key.view, &subkey)))
}

#[cfg(windows)]
pub(crate) fn is_registered(key: &RegistryKey) -> io::Result<bool> {
    let subkeys = read_registry(key.view, UNINSTALL, &[])?;
    Ok(subkeys.iter().any(|subkey| subkey.name == key.name))
}

fn describe(view: RegistryView, subkey: &RegistrySubkey) -> Application {
    let name = subkey.find_text("DisplayName").and_then(clean_field);
    let name = name.unwrap_or_else(|| clean_text(subkey.name.as_ref()));
    let uses_windows_installer = subkey.find_number("WindowsInstaller") == Some(YES);
    let has_product_code = uses_windows_installer && is_product_code(&subkey.name);
    let uninstaller = subkey.find_text("UninstallString").map(str::to_string);
    let key = RegistryKey {
        view,
        name: subkey.name.clone(),
    };
    let product_code = has_product_code.then(|| Identifier::ProductCode(subkey.name.clone()));
    let units = subkey
        .find_number("EstimatedSize")
        .filter(|units| *units > 0);
    let bytes = units.map(|units| u64::from(units) * BYTES_IN_THE_UNIT_OF_SIZES);
    Application {
        version: subkey.find_text("DisplayVersion").and_then(clean_field),
        publisher: subkey.find_text("Publisher").and_then(clean_field),
        identifiers: std::iter::once(Identifier::RegistryKey(key))
            .chain(product_code)
            .collect(),
        place: subkey.find_text("InstallLocation").and_then(read_folder),
        size: bytes.map_or(Size::Unknown, Size::Estimated),
        locked: (uninstaller.is_none() && !has_product_code).then_some(Locked::NoUninstaller),
        uninstaller,
        ..Application::new(Source::Registered, name)
    }
}

fn read_marking(subkey: &RegistrySubkey, shared: Option<&SharedProducts>) -> Marking {
    let is_marked = |name| subkey.find_number(name) == Some(YES);
    if is_marked("SystemComponent") {
        return Marking::Needed(SYSTEM_COMPONENT);
    }
    if is_marked("NoRemove") {
        return Marking::Needed(NOT_REMOVABLE);
    }
    match shared {
        None => Marking::Unknown,
        Some(shared) if shared.contain(&subkey.name) => Marking::Needed(SHARED),
        Some(_) => Marking::Ordinary,
    }
}

fn read_folder(written: &str) -> Option<PathBuf> {
    let folder = written.trim().trim_matches('"');
    let has_control_character = folder.contains(char::is_control);
    let is_on_a_lettered_disk =
        matches!(folder.as_bytes(), [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic());
    (is_on_a_lettered_disk && !has_control_character).then(|| folder.into())
}
