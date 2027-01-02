use std::collections::HashSet;
use std::path::Path;

use quick_xml::events::{BytesStart, Event};
use quick_xml::name::{Namespace, ResolveResult};
use quick_xml::{NsReader, XmlVersion};

use crate::upkeep::computer::Computer;

const NAMESPACE: Namespace = Namespace("http://www.freedesktop.org/standards/shared-mime-info");
const LARGEST_PACKAGE: u64 = 20_000_000;
const KNOWN_TO_EVERY_READER: [&str; 5] = ["amp", "apos", "gt", "lt", "quot"];

struct NotUnderstood;

pub(super) fn read_explained_types(computer: &Computer, packages: &Path) -> HashSet<String> {
    let files = computer.local.list_folder(packages).unwrap_or_default();
    let files = files.iter().filter(|file| {
        let ending = file.extension();
        ending.is_some_and(|ending| ending == "xml")
    });
    let contents = files.filter_map(|file| {
        let content = computer.local.read_start(file, LARGEST_PACKAGE + 1).ok()?;
        (content.len() as u64 <= LARGEST_PACKAGE).then_some(content)
    });
    let texts = contents.filter_map(|content| String::from_utf8(content).ok());
    let types = texts.filter_map(|text| read_types(&text).ok());
    types.flatten().collect()
}

fn read_types(text: &str) -> Result<Vec<String>, NotUnderstood> {
    let mut reader = NsReader::from_str(text);
    let mut types = Vec::new();
    let mut depth = 0;
    let mut has_begun = false;
    loop {
        let (namespace, event) = reader.read_resolved_event().map_err(|_| NotUnderstood)?;
        let is_known = namespace == ResolveResult::Bound(NAMESPACE);
        match &event {
            Event::Start(element) | Event::Empty(element) => {
                let name = element.local_name();
                let is_root = depth == 0;
                if is_root && (has_begun || !is_known || name.as_ref() != "mime-info") {
                    return Err(NotUnderstood);
                }
                has_begun = true;
                if depth == 1 && is_known && name.as_ref() == "mime-type" {
                    types.extend(read_type(element)?);
                }
                if matches!(event, Event::Start(_)) {
                    depth += 1;
                }
            }
            Event::End(_) => depth -= 1,
            Event::Text(text) if depth == 0 && !text.trim_ascii().is_empty() => {
                return Err(NotUnderstood);
            }
            Event::GeneralRef(name) => {
                let name: &str = name;
                if !name.starts_with('#') && !KNOWN_TO_EVERY_READER.contains(&name) {
                    return Err(NotUnderstood);
                }
            }
            Event::Eof if depth == 0 && has_begun => return Ok(types),
            Event::Eof => return Err(NotUnderstood),
            _ => {}
        }
    }
}

fn read_type(element: &BytesStart) -> Result<Option<String>, NotUnderstood> {
    let mut found = None;
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| NotUnderstood)?;
        let value = attribute
            .normalized_value(XmlVersion::Explicit1_0)
            .map_err(|_| NotUnderstood)?;
        if attribute.key.as_ref() == "type" {
            found = Some(value.to_ascii_lowercase());
        }
    }
    Ok(found)
}
