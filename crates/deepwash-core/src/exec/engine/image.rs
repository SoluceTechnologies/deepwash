use std::collections::BTreeSet;

use super::{EngineOps, FoundImage, ImageRemoval, ObjectError};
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
    let answer = if shown.references.is_empty() {
        remove_reference(engine, cleared, shown, shown.id)?
    } else {
        remove_references_until_it_is_gone(engine, cleared, shown)?
    };
    match answer {
        ImageRemoval::WholeImage => Ok(()),
        ImageRemoval::OnlyTheName => Err(ObjectError::OnlyNamesRemoved {
            removed: shown.references.iter().cloned().collect(),
        }),
    }
}

fn remove_references_until_it_is_gone(
    engine: &dyn EngineOps,
    cleared: &Cleared,
    shown: &ShownImage,
) -> Result<ImageRemoval, ObjectError> {
    for (index, reference) in shown.references.iter().enumerate() {
        let answer = remove_reference(engine, cleared, shown, reference);
        let answer = answer.map_err(|cause| {
            if index == 0 {
                return cause;
            }
            ObjectError::PartlyRemoved {
                removed: shown.references.iter().take(index).cloned().collect(),
                reference: reference.clone(),
                cause: Box::new(cause),
            }
        })?;
        if answer == ImageRemoval::WholeImage {
            return Ok(answer);
        }
    }
    Ok(ImageRemoval::OnlyTheName)
}

fn remove_reference(
    engine: &dyn EngineOps,
    cleared: &Cleared,
    shown: &ShownImage,
    reference: &str,
) -> Result<ImageRemoval, ObjectError> {
    let label = reference.to_string();
    let Some(found) = engine.find_image(reference)? else {
        return Err(Refusal::EngineObjectGone { label }.into());
    };
    if found.id != shown.id || shown.is_missing_a_name_of(&found) {
        return Err(Refusal::EngineObjectReplaced { label }.into());
    }
    let answer = engine.remove_image_ref(cleared, reference);
    answer.map_err(|error| ObjectError::after_removing(reference, error))
}

impl ShownImage<'_> {
    fn is_missing_a_name_of(&self, found: &FoundImage) -> bool {
        let has_new_tag = found.tags.iter().any(|tag| !self.references.contains(tag));
        let has_new_digest = found
            .digests
            .iter()
            .any(|digest| !self.digests.contains(digest) && !self.repeats_a_shown_name(digest));
        has_new_tag || has_new_digest
    }

    fn repeats_a_shown_name(&self, digest: &str) -> bool {
        let Some((repository, value)) = digest.split_once('@') else {
            return false;
        };
        let has_same_repository = |tag: &String| {
            tag.rsplit_once(':')
                .is_some_and(|(of_the_tag, _)| of_the_tag == repository)
        };
        value == self.id && self.references.iter().any(has_same_repository)
    }
}
