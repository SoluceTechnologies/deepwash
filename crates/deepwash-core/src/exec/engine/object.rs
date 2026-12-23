use std::time::Duration;

use super::{EngineError, EngineOps};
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
        "part of the image is gone, but its name '{}' was not removed: {source}. Scan again to see what is left",
        clean_text(.reference.as_ref())
    )]
    PartlyRemoved {
        reference: String,
        source: EngineError,
    },
}

pub fn remove_object(
    engine: &dyn EngineOps,
    cleared: Cleared,
    cache_unused_for: Duration,
) -> Result<Option<u64>, ObjectError> {
    let (kind, id, references) = match cleared.target() {
        Target::Docker { kind, id, refs, .. } => (kind, id, refs),
        Target::Path { path, .. } => {
            let label = path.display().to_string();
            return Err(Refusal::WrongTarget { label }.into());
        }
    };
    match kind {
        DockerKind::Container => engine.remove_container(id, NEVER_FORCED)?,
        DockerKind::Image if references.is_empty() => engine.remove_image_ref(id)?,
        DockerKind::Image => remove_every_reference(engine, references)?,
        DockerKind::Network => engine.remove_network(id)?,
        DockerKind::Volume => engine.remove_volume(id)?,
        DockerKind::BuildCache => return Ok(Some(engine.prune_cache(cache_unused_for)?)),
        DockerKind::BuildRecords => engine.remove_build_records()?,
    }
    Ok(None)
}

fn remove_every_reference(
    engine: &dyn EngineOps,
    references: &[String],
) -> Result<(), ObjectError> {
    for (index, reference) in references.iter().enumerate() {
        engine.remove_image_ref(reference).map_err(|source| {
            if index == 0 {
                return ObjectError::NotRemoved(source);
            }
            ObjectError::PartlyRemoved {
                reference: reference.clone(),
                source,
            }
        })?;
    }
    Ok(())
}
