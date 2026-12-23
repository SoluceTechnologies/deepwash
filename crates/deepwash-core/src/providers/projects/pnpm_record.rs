use std::collections::HashMap;

use serde::Deserialize;

use super::install_records::{Form, NamedPackages, PackagePlace};

const KNOWN_VERSION: &str = "lockfileVersion: '9.0'";
const DEPENDENCY_LISTS: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    hoisted_locations: HashMap<String, Vec<String>>,
}

pub fn read_pnpm_packages(text: &str) -> Option<NamedPackages> {
    if text.lines().next() != Some(KNOWN_VERSION) {
        return None;
    }
    let importers = text.lines().skip_while(|line| *line != "importers:");
    let entries = importers
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' '));
    let mut named = NamedPackages::new();
    let mut packages = None;
    let mut is_dependency_list = false;
    for line in entries {
        let block = line.trim_start();
        let name = read_name_of_block(block);
        match line.len() - block.len() {
            2 => {
                packages = name.map(|folder| named.entry(folder.to_string()).or_default());
                is_dependency_list = false;
            }
            4 => is_dependency_list = name.is_some_and(|name| DEPENDENCY_LISTS.contains(&name)),
            6 if is_dependency_list => {
                if let (Some(packages), Some(name)) = (&mut packages, name) {
                    packages.insert(name.to_string(), Form::Any);
                }
            }
            _ => {}
        }
    }
    Some(named)
}

pub fn add_hoisted_packages(named: &mut NamedPackages, state: &str) {
    let Ok(state) = serde_json::from_str::<State>(state) else {
        return;
    };
    for path in state.hoisted_locations.into_values().flatten() {
        let path = path.replace('\\', "/");
        let place = PackagePlace::parse(&path).filter(|place| place.is_directly_inside);
        if let Some(place) = place
            && let Some(packages) = named.get_mut(place.folder)
        {
            packages.insert(place.name.to_string(), Form::Any);
        }
    }
}

fn read_name_of_block(block: &str) -> Option<&str> {
    let name = block.strip_suffix(':')?;
    let unquoted = name
        .strip_prefix('\'')
        .and_then(|name| name.strip_suffix('\''));
    let name = unquoted.unwrap_or(name);
    let is_plain = !name.starts_with(['#', '"', '?']) && !name.contains('\'');
    is_plain.then_some(name)
}
