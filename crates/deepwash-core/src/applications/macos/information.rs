use std::io::Cursor;
use std::path::Path;

use plist::Value;

use crate::applications::Identifier;
use crate::applications::fields::clean_field;
use crate::applications::local_paths::LocalPaths;
use crate::applications::names::is_bundle_identifier;

const INFORMATION_FILE: &str = "Contents/Info.plist";
const LARGEST_FILE: u64 = 4_000_000;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Information {
    pub identifier: Option<Identifier>,
    pub version: Option<String>,
}

pub(super) fn read_of_bundle(local: &LocalPaths, bundle: &Path) -> Result<Information, String> {
    let file = bundle.join(INFORMATION_FILE);
    let content = local.read_start(&file, LARGEST_FILE);
    let content = content.map_err(|problem| format!("its file {INFORMATION_FILE} {problem}"))?;
    read_information(&content).ok_or_else(|| format!("its file {INFORMATION_FILE} is damaged"))
}

pub(super) fn read_information(content: &[u8]) -> Option<Information> {
    let information = Value::from_reader(Cursor::new(content)).ok()?;
    let information = information.as_dictionary()?;
    let find = |key: &str| information.get(key)?.as_string();
    let identifier = find("CFBundleIdentifier").filter(|found| is_bundle_identifier(found));
    let version = find("CFBundleShortVersionString").or_else(|| find("CFBundleVersion"));
    Some(Information {
        identifier: identifier.map(|found| Identifier::BundleId(found.to_string())),
        version: version.and_then(clean_field),
    })
}
