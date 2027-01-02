use std::collections::BTreeSet;

use super::object_error::WhatIsLeft;
use super::{EngineOps, FoundImage, ImageRemoval, ObjectError};
use crate::providers::docker::{is_a_digest, read_repository};
use crate::safety::{Cleared, Refusal};

pub struct ShownImage<'cleared> {
    pub id: &'cleared str,
    pub references: &'cleared BTreeSet<String>,
    pub digests: &'cleared BTreeSet<String>,
}

pub fn remove_image(
    engine: &dyn EngineOps,
    cleared: &Cleared,
    shown: &ShownImage,
) -> Result<(), ObjectError> {
    let mut removed = Vec::new();
    for name in list_names_to_ask(shown.id, shown.references) {
        match remove_name(engine, cleared, shown, name) {
            Ok(ImageRemoval::WholeImage) => return Ok(()),
            Ok(ImageRemoval::OnlyTheName) => removed.push(name.to_string()),
            Err(cause) if removed.is_empty() => return Err(cause),
            Err(cause) if went_with_the_name_before(name, &cause) => {}
            Err(cause) => {
                return Err(ObjectError::PartlyRemoved {
                    removed,
                    reference: name.into(),
                    cause: Box::new(cause),
                });
            }
        }
    }
    removed.retain(|name| name != shown.id);
    let what_is_left = match engine.find_image(shown.id) {
        Ok(None) => return Ok(()),
        Ok(Some(_)) => WhatIsLeft::TheImage,
        Err(_) => WhatIsLeft::NotKnown,
    };
    Err(ObjectError::OnlyNamesRemoved {
        removed,
        what_is_left,
    })
}

pub fn list_names_to_ask<'image>(
    id: &'image str,
    references: &'image BTreeSet<String>,
) -> Vec<&'image str> {
    let names: Vec<&str> = references.iter().map(String::as_str).collect();
    match names[..] {
        [] => vec![id],
        [only_name] if is_a_digest(only_name) => vec![id],
        _ => names,
    }
}

fn went_with_the_name_before(name: &str, cause: &ObjectError) -> bool {
    let is_gone = matches!(
        cause,
        ObjectError::Refused(Refusal::EngineObjectGone { .. })
    );
    is_gone && is_a_digest(name)
}

fn remove_name(
    engine: &dyn EngineOps,
    cleared: &Cleared,
    shown: &ShownImage,
    name: &str,
) -> Result<ImageRemoval, ObjectError> {
    let label = name.to_string();
    let Some(found) = engine.find_image(name)? else {
        return Err(Refusal::EngineObjectGone { label }.into());
    };
    if found.id != shown.id || shown.lacks_a_tag_of(&found) {
        return Err(Refusal::EngineObjectReplaced { label }.into());
    }
    if let Some(digest) = shown.find_new_digest(&found) {
        let digest = digest.into();
        return Err(Refusal::UnshownDigest { label, digest }.into());
    }
    let answer = engine.remove_image_ref(cleared, name);
    answer.map_err(|error| ObjectError::after_removing(name, error))
}

impl ShownImage<'_> {
    fn lacks_a_tag_of(&self, found: &FoundImage) -> bool {
        found.tags.iter().any(|tag| !self.references.contains(tag))
    }

    fn find_new_digest<'found>(&self, found: &'found FoundImage) -> Option<&'found str> {
        let mut digests = found.digests.iter().map(String::as_str);
        digests.find(|digest| !self.digests.contains(*digest) && !self.repeats_a_shown_name(digest))
    }

    fn repeats_a_shown_name(&self, digest: &str) -> bool {
        let is_the_image = digest
            .split_once('@')
            .is_some_and(|(_, value)| value == self.id);
        let mut tags = self.references.iter();
        is_the_image && tags.any(|tag| read_repository(tag) == read_repository(digest))
    }
}
