use super::image::{ShownImage, remove_image};
use super::same_engine::check_still_the_same_engine;
use super::{EngineError, EngineOps, ObjectError};
use crate::model::{CacheAge, CacheLimit, DockerKind, Size, Target};
use crate::safety::{Cleared, Refusal};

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
        Target::Owner { command, .. } => {
            let label = command.name().to_string();
            return Err(Refusal::WrongTarget { label }.into());
        }
        Target::Report { .. } => {
            let label = "a report".into();
            return Err(Refusal::WrongTarget { label }.into());
        }
    };
    let explain = |error| ObjectError::after_removing(id, error);
    match kind {
        DockerKind::Container => match cleared.force_permit() {
            Some(_) => engine.remove_running_container(&cleared).map_err(explain)?,
            None => engine.remove_container(&cleared).map_err(explain)?,
        },
        DockerKind::Image => {
            let shown = ShownImage {
                id,
                references,
                digests,
            };
            check_still_the_same_engine(engine, cleared.target())?;
            remove_image(engine, &cleared, &shown)?;
        }
        DockerKind::Network => engine.remove_network(&cleared).map_err(explain)?,
        DockerKind::Volume => {
            check_same_volume(engine, id, created.as_deref())?;
            engine.remove_volume(&cleared).map_err(explain)?;
        }
        DockerKind::BuildCache => {
            check_still_the_same_engine(engine, cleared.target())?;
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
