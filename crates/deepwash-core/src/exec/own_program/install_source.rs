use std::io;
use std::path::{Path, PathBuf};

use super::records::{PACKAGE, find_formula_of_homebrew, find_root_of_cargo};
use crate::applications::{Ask, Source, find_package_of};
use crate::platform::resolve_path;
use crate::safety::System;
use crate::sanitize::clean_text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallSource {
    Homebrew(String),
    Cargo(PathBuf),
    Apt,
    AnotherPackage(String),
    ByHand,
}

pub(super) fn find_running_file(running: Result<&Path, &io::Error>) -> Result<PathBuf, String> {
    let running = running.map_err(ToString::to_string)?;
    let file = resolve_path(running).map_err(|error| error.to_string())?;
    if is_named_as_deepwash(&file) {
        return Ok(file);
    }
    let other = clean_text(file.as_os_str());
    Err(format!("'{other}' runs, which has another name"))
}

pub(super) fn find_source(file: &Path, system: System, ask: Ask) -> Result<InstallSource, String> {
    if let Some(formula) = find_formula_of_homebrew(file) {
        return Ok(InstallSource::Homebrew(clean_text(formula)));
    }
    if let Some(root) = find_root_of_cargo(file)? {
        return Ok(InstallSource::Cargo(root));
    }
    let package = match system {
        System::Linux => find_package_of(file, ask)?,
        System::MacOs | System::Windows => None,
    };
    Ok(match package {
        Some((Source::Apt, package)) if package == PACKAGE => InstallSource::Apt,
        Some((_, package)) => InstallSource::AnotherPackage(package),
        None => InstallSource::ByHand,
    })
}

fn is_named_as_deepwash(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().as_encoded_bytes();
    let start = name.get(..PACKAGE.len());
    start.is_some_and(|start| start.eq_ignore_ascii_case(PACKAGE.as_bytes()))
}
