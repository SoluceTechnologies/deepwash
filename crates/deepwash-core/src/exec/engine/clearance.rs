use super::EngineError;
use crate::model::{CacheAge, DockerKind, Target};
use crate::safety::Cleared;

pub fn find_cleared_object<'cleared>(
    host: &str,
    cleared: &'cleared Cleared,
    wanted: DockerKind,
) -> Result<&'cleared str, EngineError> {
    match cleared.target() {
        Target::Docker {
            engine, kind, id, ..
        } if engine == host && *kind == wanted => Ok(id),
        _ => Err(refuse(wanted.name())),
    }
}

pub fn check_reference_is_cleared(cleared: &Cleared, reference: &str) -> Result<(), EngineError> {
    match cleared.target() {
        Target::Docker { id, refs, .. }
            if refs.contains(reference) || (refs.is_empty() && id == reference) =>
        {
            Ok(())
        }
        _ => Err(refuse(reference)),
    }
}

pub fn check_age_is_cleared(cleared: &Cleared, age: CacheAge) -> Result<(), EngineError> {
    match cleared.target() {
        Target::Docker {
            cache_limit: Some(limit),
            ..
        } if limit.allows(age) => Ok(()),
        _ => Err(refuse(DockerKind::BuildCache.name())),
    }
}

fn refuse(name: &str) -> EngineError {
    EngineError::NotCleared { name: name.into() }
}
