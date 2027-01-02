use std::path::Path;

use super::package_rows::{DEBIAN, HOLDS_DEEPWASH, PACMAN, PackageRow, REGISTERED, RPM, STORE};
use crate::applications::{
    Application, Identifier, Installed, Marking, PackageName, Source, leave_out_architecture,
};
use crate::model::OwnerCommand;
use crate::safety::comparable_path::ComparablePath;
use crate::safety::system::System;

const PART_OF_MACOS: &str = "it is a part of macOS";
const WHOLE_DISK: &str = "it says that it fills a whole disk, so nobody can tell what would go";
const NOT_TOLD: &str = "nobody can tell whether the system needs it";
const NOT_INSTALLED: &str = "it is not in the list of installed packages";

const SYSTEM_FOLDER_OF_MACOS: &str = "/System";
const PATTERN_MARKS: [char; 3] = ['*', '?', '['];
const VENDOR_OF_MACOS: &str = "com.apple.";

pub fn find_protection(system: System, application: &Application) -> Option<&'static str> {
    match application.marking {
        Marking::Needed(reason) => return Some(reason),
        Marking::Unknown => return Some(NOT_TOLD),
        Marking::Ordinary => {}
    }
    let mut identifiers = application.identifiers.iter();
    identifiers
        .find_map(|identifier| match identifier {
            Identifier::Package(name) => find_row(application.source, name).map(|row| row.1),
            Identifier::StoreFamily(name) => find_row(Source::Store, name).map(|row| row.1),
            Identifier::BundleId(name) => is_of_macos(name).then_some(PART_OF_MACOS),
            _ => None,
        })
        .or_else(|| {
            let is_registered = application.source == Source::Registered;
            let row = is_registered.then(|| find_row(Source::Registered, &application.name));
            row.flatten().map(|row| row.1)
        })
        .or_else(|| {
            let place = application.place.as_deref();
            if place.is_some_and(|place| is_a_whole_disk(system, place)) {
                return Some(WHOLE_DISK);
            }
            let folder = Path::new(SYSTEM_FOLDER_OF_MACOS);
            let is_inside = place.is_some_and(|place| holds(system, folder, place));
            (system == System::MacOs && is_inside).then_some(PART_OF_MACOS)
        })
}

pub fn find_protected_package<'a>(
    system: System,
    names: &'a [PackageName],
    installed: &Installed,
) -> Option<(&'a PackageName, &'static str)> {
    names.iter().find_map(|name| {
        let found = installed.find_packages(name);
        if found.is_empty() {
            return Some((name, NOT_INSTALLED));
        }
        let mut reasons = found.iter().filter_map(|one| find_protection(system, one));
        reasons.next().map(|reason| (name, reason))
    })
}

pub(in crate::safety) fn find_protected_name(
    command: OwnerCommand,
    names: &[String],
) -> Option<(&str, &'static str)> {
    let source = command.find_source()?;
    names.iter().find_map(|name| {
        let (_, reason) = find_row(source, name)?;
        Some((name.as_str(), *reason))
    })
}

pub(crate) fn mark_what_holds_deepwash(
    system: System,
    application: &mut Application,
    own_program: &Path,
) {
    let place = application.place.as_deref();
    let holds_it =
        |place: &Path| !is_a_whole_disk(system, place) && holds(system, place, own_program);
    if place.is_some_and(holds_it) {
        application.marking = Marking::Needed(HOLDS_DEEPWASH);
    }
}

pub(in crate::safety) fn find_row(source: Source, name: &str) -> Option<&'static PackageRow> {
    let rows = match source {
        Source::Apt => DEBIAN,
        Source::Dnf | Source::Zypper => RPM,
        Source::Pacman => PACMAN,
        Source::Store => STORE,
        Source::Registered => REGISTERED,
        Source::Snap
        | Source::Flatpak { .. }
        | Source::AppImage
        | Source::DesktopEntry
        | Source::Bundle
        | Source::Cask => return None,
    };
    let name = leave_out_architecture(source, name);
    rows.iter().find(|(row, _)| fits(row, name))
}

pub(crate) fn fits(row: &str, name: &str) -> bool {
    match row.find(PATTERN_MARKS) {
        Some(end) => name.starts_with(&row[..end]),
        None => name.eq_ignore_ascii_case(row),
    }
}

pub(crate) fn is_of_macos(identifier: &str) -> bool {
    let start = identifier.get(..VENDOR_OF_MACOS.len());
    start.is_some_and(|start| start.eq_ignore_ascii_case(VENDOR_OF_MACOS))
}

fn is_a_whole_disk(system: System, place: &Path) -> bool {
    ComparablePath::new(system, place).is_filesystem_root()
}

fn holds(system: System, folder: &Path, place: &Path) -> bool {
    let folder = ComparablePath::new(system, folder);
    folder.is_same_or_above(&ComparablePath::new(system, place))
}
