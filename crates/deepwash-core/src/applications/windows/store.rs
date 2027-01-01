use crate::applications::fields::clean_field;
use crate::applications::names::{is_store_family, is_store_package};
use crate::applications::{Application, Identifier, Installed, Source};
use crate::platform::{StorePackage, read_store_packages};

const TEXT_THAT_WAS_NOT_FOUND: &str = "ms-resource:";

pub(super) fn list() -> Installed {
    match read_store_packages() {
        Ok(packages) => describe_packages(packages),
        Err(error) => {
            let why = format!("The list of Store applications failed: {error}");
            Installed::failed(Source::Store, why)
        }
    }
}

pub(super) fn describe_packages(packages: Vec<StorePackage>) -> Installed {
    let mut installed = Installed::default();
    let mut damaged = 0;
    for package in packages {
        if !is_store_family(&package.family) || !is_store_package(&package.full_name) {
            damaged += 1;
            continue;
        }
        let is_an_application = package.is_an_application;
        let application = describe(package);
        if is_an_application {
            installed.applications.push(application);
        } else {
            installed.others.push(application);
        }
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
    Application {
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
