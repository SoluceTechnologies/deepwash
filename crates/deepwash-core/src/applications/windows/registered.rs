use std::path::PathBuf;

use crate::applications::fields::clean_field;
use crate::applications::names::is_product_code;
use crate::applications::{
    Application, Identifier, Installed, Locked, RegistryKey, RegistryView, Source,
};
use crate::model::Size;
use crate::platform::{RegistrySubkey, read_registry};
use crate::sanitize::clean_text;

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const VALUES: [&str; 9] = [
    "DisplayName",
    "DisplayVersion",
    "EstimatedSize",
    "InstallLocation",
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
const BYTES_IN_THE_UNIT_OF_SIZES: u64 = 1_024;
const YES: u32 = 1;

pub(super) fn list() -> Installed {
    let mut installed = Installed::default();
    for view in VIEWS {
        match read_registry(view, UNINSTALL, &VALUES) {
            Ok(subkeys) => installed.merge(describe_registered(view, subkeys)),
            Err(error) => {
                let why = format!("The list of uninstallers in the registry failed: {error}");
                installed.add_problem(Source::Registered, why);
            }
        }
    }
    installed
}

pub(super) fn describe_registered(view: RegistryView, subkeys: Vec<RegistrySubkey>) -> Installed {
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
        let application = describe(view, &subkey);
        if has_name && !is_hidden && !is_part_of_another {
            installed.applications.push(application);
        } else {
            installed.others.push(application);
        }
    }
    installed
}

fn describe(view: RegistryView, subkey: &RegistrySubkey) -> Application {
    let name = subkey.find_text("DisplayName").and_then(clean_field);
    let name = name.unwrap_or_else(|| clean_text(subkey.name.as_ref()));
    let uses_windows_installer = subkey.find_number("WindowsInstaller") == Some(YES);
    let has_product_code = uses_windows_installer && is_product_code(&subkey.name);
    let has_uninstaller = subkey.find_text("UninstallString").is_some();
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
        locked: (!has_uninstaller && !has_product_code).then_some(Locked::NoUninstaller),
        ..Application::new(Source::Registered, name)
    }
}

fn read_folder(written: &str) -> Option<PathBuf> {
    let folder = written.trim().trim_matches('"');
    let has_control_character = folder.contains(char::is_control);
    let is_on_a_lettered_disk =
        matches!(folder.as_bytes(), [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic());
    (is_on_a_lettered_disk && !has_control_character).then(|| folder.into())
}
