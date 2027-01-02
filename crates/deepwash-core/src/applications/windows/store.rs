use crate::applications::fields::clean_field;
use crate::applications::names::{is_store_family, is_store_package};
use crate::applications::{Application, Identifier, Installed, Marking, Source, TraceKind};
use crate::platform::{StorePackage, read_store_packages};

const PART_OF_WINDOWS: &str = "it is signed as a part of Windows";
const TEXT_THAT_WAS_NOT_FOUND: &str = "ms-resource:";

pub(super) fn list() -> Installed {
    match read_store_packages() {
        Ok(packages) => describe_packages(packages).tell_when_whole(TraceKind::StoreData),
        Err(error) => {
            let why = format!("The list of Store applications failed: {error}");
            Installed::failed(Source::Store, why)
        }
    }
}

pub(super) fn describe_packages(packages: Vec<StorePackage>) -> Installed {
    let mut installed = Installed::default();
    let mut damaged = 0;
    let mut without_an_entry = 0;
    for package in packages {
        if !is_store_family(&package.family) || !is_store_package(&package.full_name) {
            damaged += 1;
            continue;
        }
        let has_an_entry = package.has_an_entry_to_start_it;
        let is_an_application = package.is_an_application && has_an_entry;
        without_an_entry += usize::from(package.is_an_application && !has_an_entry);
        let application = describe(package);
        if is_an_application {
            installed.applications.push(application);
        } else {
            installed.others.push(application);
        }
    }
    if without_an_entry > 0 {
        let why = format!(
            "Store packages without an entry in the Start menu: {without_an_entry}. They are parts of something else, and are not listed"
        );
        installed.notes.push(why);
    }
    if damaged > 0 {
        let why = format!("{damaged} Store packages did not tell what they are");
        installed.add_problem(Source::Store, why);
    }
    installed
}

fn describe(package: StorePackage) -> Application {
    let shown_name = package.display_name.as_deref();
    let shown_name = shown_name.filter(|name| !name.starts_with(TEXT_THAT_WAS_NOT_FOUND));
    let name = shown_name.and_then(clean_field);
    let family_name = package.family.split('_').next().unwrap_or_default();
    let marking = match package.is_signed_as_a_part_of_windows {
        None => Marking::Unknown,
        Some(true) => Marking::Needed(PART_OF_WINDOWS),
        Some(false) => Marking::Ordinary,
    };
    Application {
        marking,
        version: package.version.as_deref().and_then(clean_field),
        publisher: package.publisher.as_deref().and_then(clean_field),
        place: package.place,
        identifiers: vec![
            Identifier::StoreFamily(package.family.clone()),
            Identifier::Package(package.full_name),
        ],
        ..Application::new(
            Source::Store,
            name.unwrap_or_else(|| family_name.to_string()),
        )
    }
}
