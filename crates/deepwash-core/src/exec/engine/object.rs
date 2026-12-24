use super::image::{ShownImage, remove_image};
use super::{EngineError, EngineOps};
use crate::model::{CacheAge, CacheLimit, DockerKind, Size, Target};
use crate::safety::{Cleared, Refusal};
use crate::sanitize::clean_text;

#[derive(Debug, thiserror::Error)]
pub enum ObjectError {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    NotRemoved(#[from] EngineError),
    #[error(
        "the names of the image are gone, but the engine keeps the image, because something else still needs it. Scan again to see what is left"
    )]
    OnlyNamesRemoved,
    #[error(
        "part of the image is gone, but its name '{}' was not removed: {cause}. Scan again to see what is left",
        clean_text(.reference.as_ref())
    )]
    PartlyRemoved {
        reference: String,
        cause: Box<ObjectError>,
    },
}

impl ObjectError {
    pub(super) fn after_removing(label: &str, error: EngineError) -> Self {
        match error {
            EngineError::NotFound => Refusal::EngineObjectGone {
                label: label.into(),
            }
            .into(),
            other => other.into(),
        }
    }
}

pub fn remove_object(
    engine: &dyn EngineOps,
    cleared: Cleared,
) -> Result<Option<Size>, ObjectError> {
    let (kind, id, references, digests, created, cache_limit) = match cleared.target() {
        Target::Docker {
            kind,
            id,
            refs,
            digests,
            created,
            cache_limit,
            ..
        } => (kind, id, refs, digests, created, cache_limit),
        Target::Path { path, .. } => {
            let label = path.display().to_string();
            return Err(Refusal::WrongTarget { label }.into());
        }
    };
    let explain = |error| ObjectError::after_removing(id, error);
    match kind {
        DockerKind::Container => match cleared.force_permit() {
            Some(permit) => engine.remove_running_container(permit).map_err(explain)?,
            None => engine.remove_container(&cleared).map_err(explain)?,
        },
        DockerKind::Image => {
            let shown = ShownImage {
                id,
                references,
                digests,
            };
            remove_image(engine, &cleared, &shown)?;
        }
        DockerKind::Network => engine.remove_network(&cleared).map_err(explain)?,
        DockerKind::Volume => {
            check_same_volume(engine, id, created.as_deref())?;
            engine.remove_volume(&cleared).map_err(explain)?;
        }
        DockerKind::BuildCache => {
            let age = match cache_limit {
                Some(limit) => count_age(engine, *limit)?,
                None => None,
            };
            let label = id.clone();
            let unused_for = age.ok_or(Refusal::CacheAgeUnknown { label })?;
            return Ok(Some(engine.prune_cache(&cleared, unused_for)?));
        }
    }
    Ok(None)
}

fn count_age(engine: &dyn EngineOps, limit: CacheLimit) -> Result<Option<CacheAge>, EngineError> {
    match limit {
        CacheLimit::EveryUnusedRecord => Ok(Some(CacheAge::EveryAge)),
        CacheLimit::UnusedSince { .. } => {
            let engine_time = engine.read_time()?;
            Ok(engine_time.and_then(|now| limit.count_age(now)))
        }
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
