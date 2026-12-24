use std::collections::BTreeSet;
use std::time::SystemTime;

use super::{EngineError, EngineOps};
use crate::model::{DockerKind, Size, Target};
use crate::safety::{Cleared, Refusal};
use crate::sanitize::clean_text;

#[derive(Debug, thiserror::Error)]
pub enum ObjectError {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    NotRemoved(#[from] EngineError),
    #[error(
        "part of the image is gone, but its name '{}' was not removed: {cause}. Scan again to see what is left",
        clean_text(.reference.as_ref())
    )]
    PartlyRemoved {
        reference: String,
        cause: Box<ObjectError>,
    },
}

pub fn remove_object(
    engine: &dyn EngineOps,
    cleared: Cleared,
) -> Result<Option<Size>, ObjectError> {
    let (kind, id, references, created, cache_limit) = match cleared.target() {
        Target::Docker {
            kind,
            id,
            refs,
            created,
            cache_limit,
            ..
        } => (kind, id, refs, created, cache_limit),
        Target::Path { path, .. } => {
            let label = path.display().to_string();
            return Err(Refusal::WrongTarget { label }.into());
        }
    };
    match kind {
        DockerKind::Container => match cleared.force_permit() {
            Some(permit) => engine.remove_running_container(permit)?,
            None => engine.remove_container(id)?,
        },
        DockerKind::Image if references.is_empty() => remove_reference(engine, id, id, references)?,
        DockerKind::Image => remove_every_reference(engine, id, references)?,
        DockerKind::Network => engine.remove_network(id)?,
        DockerKind::Volume => {
            check_same_volume(engine, id, created.as_deref())?;
            engine.remove_volume(id)?;
        }
        DockerKind::BuildCache => {
            let label = id.clone();
            let age = cache_limit.and_then(|limit| limit.count_age(SystemTime::now()));
            let unused_for = age.ok_or(Refusal::CacheAgeUnknown { label })?;
            return Ok(Some(engine.prune_cache(unused_for)?));
        }
    }
    Ok(None)
}

fn remove_every_reference(
    engine: &dyn EngineOps,
    id: &str,
    references: &BTreeSet<String>,
) -> Result<(), ObjectError> {
    for (index, reference) in references.iter().enumerate() {
        remove_reference(engine, id, reference, references).map_err(|cause| {
            if index == 0 {
                return cause;
            }
            ObjectError::PartlyRemoved {
                reference: reference.clone(),
                cause: Box::new(cause),
            }
        })?;
    }
    Ok(())
}

fn remove_reference(
    engine: &dyn EngineOps,
    id: &str,
    reference: &str,
    shown_references: &BTreeSet<String>,
) -> Result<(), ObjectError> {
    let label = reference.to_string();
    let Some(found) = engine.find_image(reference)? else {
        return Err(Refusal::EngineObjectGone { label }.into());
    };
    let has_new_name = found.tags.iter().any(|tag| !shown_references.contains(tag));
    if found.id != id || has_new_name {
        return Err(Refusal::EngineObjectReplaced { label }.into());
    }
    Ok(engine.remove_image_ref(reference)?)
}

fn check_same_volume(
    engine: &dyn EngineOps,
    name: &str,
    created: Option<&str>,
) -> Result<(), ObjectError> {
    let label = name.to_string();
    let Some(found) = engine.find_volume(name)? else {
        return Err(Refusal::EngineObjectGone { label }.into());
    };
    match (created, found.created.as_deref()) {
        (Some(shown), Some(current)) if shown == current => Ok(()),
        (Some(_), Some(_)) => Err(Refusal::EngineObjectReplaced { label }.into()),
        _ => Err(Refusal::UnexpectedState { label }.into()),
    }
}
