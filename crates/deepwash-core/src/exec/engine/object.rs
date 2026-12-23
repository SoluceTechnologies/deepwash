use std::time::Duration;

use super::{EngineError, EngineOps, FoundImage};
use crate::model::{DockerKind, Target};
use crate::safety::{Cleared, Refusal};
use crate::sanitize::clean_text;

const NEVER_FORCED: bool = false;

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
    cache_unused_for: Duration,
) -> Result<Option<u64>, ObjectError> {
    let (kind, id, references, created) = match cleared.target() {
        Target::Docker {
            kind,
            id,
            refs,
            created,
            ..
        } => (kind, id, refs, created),
        Target::Path { path, .. } => {
            let label = path.display().to_string();
            return Err(Refusal::WrongTarget { label }.into());
        }
    };
    match kind {
        DockerKind::Container => engine.remove_container(id, NEVER_FORCED)?,
        DockerKind::Image if references.is_empty() => remove_image_without_name(engine, id)?,
        DockerKind::Image => remove_every_reference(engine, id, references)?,
        DockerKind::Network => engine.remove_network(id)?,
        DockerKind::Volume => {
            check_same_volume(engine, id, created.as_deref())?;
            engine.remove_volume(id)?;
        }
        DockerKind::BuildCache => return Ok(Some(engine.prune_cache(cache_unused_for)?)),
        DockerKind::BuildRecords => engine.remove_build_records()?,
    }
    Ok(None)
}

fn remove_every_reference(
    engine: &dyn EngineOps,
    id: &str,
    references: &[String],
) -> Result<(), ObjectError> {
    for (index, reference) in references.iter().enumerate() {
        remove_reference(engine, id, reference).map_err(|cause| {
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

fn remove_reference(engine: &dyn EngineOps, id: &str, reference: &str) -> Result<(), ObjectError> {
    check_same_image(engine, id, reference)?;
    Ok(engine.remove_image_ref(reference)?)
}

fn remove_image_without_name(engine: &dyn EngineOps, id: &str) -> Result<(), ObjectError> {
    let found = check_same_image(engine, id, id)?;
    if !found.tags.is_empty() {
        return Err(Refusal::EngineObjectReplaced { label: id.into() }.into());
    }
    Ok(engine.remove_image_ref(id)?)
}

fn check_same_image(
    engine: &dyn EngineOps,
    id: &str,
    name: &str,
) -> Result<FoundImage, ObjectError> {
    let label = name.to_string();
    match engine.find_image(name)? {
        None => Err(Refusal::EngineObjectGone { label }.into()),
        Some(found) if found.id != id => Err(Refusal::EngineObjectReplaced { label }.into()),
        Some(found) => Ok(found),
    }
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
