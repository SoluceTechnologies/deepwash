use std::collections::HashMap;

use super::{ANOTHER_FORM, Answer, CHANGES_MORE, Removed, check_count};
use crate::applications::{Source, is_package_name};

const SUMMARY: &str = "<install-summary ";
const END_OF_THE_SUMMARY: &str = "</install-summary>";
const COUNT: &str = "packages-to-change";
const REMOVES: [&str; 2] = ["to-remove", "/to-remove"];
const ENTRY: &str = "solvable";
const PARTS_OF_AN_ENTRY: [&str; 3] = ["/solvable", "description", "/description"];
const OTHER_CHANGES: &str = "to-";
const PACKAGE: &str = "package";
const NOTHING: &str = "Nothing to do.";

pub(super) fn read(text: &str) -> Answer {
    let Some((_, after)) = text.split_once(SUMMARY) else {
        let has_nothing_to_do = text.contains(NOTHING);
        return has_nothing_to_do.then(Vec::new).ok_or(ANOTHER_FORM);
    };
    let (summary, rest) = after.split_once(END_OF_THE_SUMMARY).ok_or(ANOTHER_FORM)?;
    if rest.contains(SUMMARY) {
        return Err(ANOTHER_FORM);
    }
    let (attributes, tags) = summary.split_once('>').ok_or(ANOTHER_FORM)?;
    let mut removed = Vec::new();
    for tag in tags.split('<').skip(1) {
        let (tag, _) = tag.split_once('>').ok_or(ANOTHER_FORM)?;
        let tag = tag.trim_end_matches('/').trim_end();
        let name = tag.split_whitespace().next().unwrap_or_default();
        match name {
            ENTRY => removed.push(read_entry(&tag[ENTRY.len()..])?),
            _ if REMOVES.contains(&name) || PARTS_OF_AN_ENTRY.contains(&name) => {}
            _ if name.trim_start_matches('/').starts_with(OTHER_CHANGES) => {
                return Err(CHANGES_MORE);
            }
            _ => return Err(ANOTHER_FORM),
        }
    }
    let attributes = read_attributes(attributes).ok_or(ANOTHER_FORM)?;
    check_count(attributes.get(COUNT).ok_or(ANOTHER_FORM)?, &removed)?;
    Ok(removed)
}

fn read_entry(attributes: &str) -> Result<Removed, &'static str> {
    let attributes = read_attributes(attributes).ok_or(ANOTHER_FORM)?;
    let find = |name: &str| attributes.get(name).copied().ok_or(ANOTHER_FORM);
    if find("type")? != PACKAGE {
        return Err(CHANGES_MORE);
    }
    let name = format!("{}.{}", find("name")?, find("arch")?);
    if !is_package_name(Source::Zypper, &name) {
        return Err(ANOTHER_FORM);
    }
    Ok(Removed {
        name,
        version: find("edition")?.to_string(),
    })
}

fn read_attributes(text: &str) -> Option<HashMap<&str, &str>> {
    let mut attributes = HashMap::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let (name, after) = rest.split_once('=')?;
        let quote = after
            .chars()
            .next()
            .filter(|letter| "\"'".contains(*letter))?;
        let (value, after) = after[1..].split_once(quote)?;
        if attributes.insert(name.trim(), value).is_some() {
            return None;
        }
        rest = after.trim_start();
    }
    Some(attributes)
}
