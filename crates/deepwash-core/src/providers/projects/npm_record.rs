use std::collections::HashMap;

use serde::Deserialize;

use super::install_records::{Form, NamedPackages, PackagePlace};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    lockfile_version: u32,
    packages: HashMap<String, Package>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Package {
    extraneous: bool,
    in_bundle: bool,
    link: bool,
}

pub fn read_npm_packages(text: &str) -> Option<NamedPackages> {
    let record: Record = serde_json::from_str(text).ok()?;
    if !matches!(record.lockfile_version, 2 | 3) {
        return None;
    }
    let mut named = NamedPackages::new();
    let mut changed_by_hand = Vec::new();
    for (path, package) in &record.packages {
        let Some(place) = PackagePlace::parse(path) else {
            named.entry(path.clone()).or_default();
            continue;
        };
        let packages = named.entry(place.folder.to_string()).or_default();
        let came_with_another = package.in_bundle && !place.is_directly_inside;
        if package.extraneous && !came_with_another {
            changed_by_hand.push(place);
        } else if place.is_directly_inside {
            let form = if package.link { Form::Link } else { Form::Any };
            packages.insert(place.name.to_string(), form);
        }
    }
    for place in changed_by_hand {
        if let Some(packages) = named.get_mut(place.folder) {
            packages.remove(place.name);
        }
    }
    Some(named)
}
