use std::io;

use windows::ApplicationModel::{Package, PackageSignatureKind, PackageVersion};
use windows::Management::Deployment::PackageManager;
use windows::core::HSTRING;

use crate::platform::installed_programs::StorePackage;

pub(crate) fn read_store_packages() -> io::Result<Vec<StorePackage>> {
    let current_user = HSTRING::new();
    let packages = PackageManager::new()?.FindPackagesByUserSecurityId(&current_user)?;
    Ok(packages
        .into_iter()
        .map(|package| describe(&package))
        .collect())
}

fn describe(package: &Package) -> StorePackage {
    let identity = package.Id().ok();
    let identity = identity.as_ref();
    let write = |text: windows::core::Result<HSTRING>| text.ok().map(|text| text.to_string_lossy());
    let is_something_else = [
        package.IsFramework(),
        package.IsResourcePackage(),
        package.IsOptional(),
    ];
    let place = write(package.InstalledPath()).filter(|place| !place.is_empty());
    StorePackage {
        family: identity
            .and_then(|identity| write(identity.FamilyName()))
            .unwrap_or_default(),
        full_name: identity
            .and_then(|identity| write(identity.FullName()))
            .unwrap_or_default(),
        display_name: write(package.DisplayName()),
        publisher: write(package.PublisherDisplayName()),
        version: identity
            .and_then(|identity| identity.Version().ok())
            .map(write_version),
        place: place.map(Into::into),
        is_signed_as_a_part_of_windows: package
            .SignatureKind()
            .ok()
            .map(|kind| kind == PackageSignatureKind::System),
        has_an_entry_to_start_it: package
            .GetAppListEntries()
            .and_then(|entries| entries.Size())
            .is_ok_and(|count| count > 0),
        is_an_application: is_something_else
            .iter()
            .all(|answer| matches!(answer, Ok(false))),
    }
}

fn write_version(version: PackageVersion) -> String {
    let PackageVersion {
        Major: major,
        Minor: minor,
        Build: build,
        Revision: revision,
    } = version;
    format!("{major}.{minor}.{build}.{revision}")
}

#[cfg(test)]
mod tests;
