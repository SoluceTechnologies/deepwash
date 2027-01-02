use std::io::Cursor;
use std::path::Path;

use plist::Value;

use super::binary_list::{TopDictionary, is_binary};
use crate::applications::Identifier;
use crate::applications::fields::clean_field;
use crate::applications::local_paths::{LocalPaths, NotLocal};
use crate::applications::names::is_bundle_identifier;

const PLACES: [&str; 4] = [
    "Contents/Info.plist",
    "WrappedBundle/Info.plist",
    "Info.plist",
    "Resources/Info.plist",
];
const KEYS: [&str; 4] = [
    "CFBundleIdentifier",
    "CFBundleShortVersionString",
    "CFBundleVersion",
    "CFBundleName",
];
const LARGEST_FILE: u64 = 4_000_000;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Information {
    pub identifier: Option<Identifier>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub problem: Option<String>,
}

pub(super) fn read_of_bundle(
    local: &LocalPaths,
    bundle: &Path,
) -> Result<Option<Information>, String> {
    for place in PLACES {
        match local.read_start(&bundle.join(place), LARGEST_FILE) {
            Ok(content) => {
                return match read_information(&content) {
                    None => Err(format!("its file {place} is damaged")),
                    information => Ok(information),
                };
            }
            Err(NotLocal::Missing) => {}
            Err(problem) => return Err(format!("its file {place} {problem}")),
        }
    }
    Ok(None)
}

fn read_information(content: &[u8]) -> Option<Information> {
    let [identifier, version, build, name] = if is_binary(content) {
        let list = TopDictionary::read(content)?;
        KEYS.map(|key| list.find_text(key))
    } else {
        let list = Value::from_reader_xml(Cursor::new(content)).ok()?;
        let list = list.as_dictionary()?;
        KEYS.map(|key| list.get(key)?.as_string().map(str::to_string))
    };
    let is_usable = identifier.as_deref().is_none_or(is_bundle_identifier);
    Some(Information {
        problem: (!is_usable).then(|| "calls itself by an identifier that cannot be one".into()),
        identifier: identifier.filter(|_| is_usable).map(Identifier::BundleId),
        name: name.filter(|name| clean_field(name).as_ref() == Some(name)),
        version: version.or(build).as_deref().and_then(clean_field),
    })
}
