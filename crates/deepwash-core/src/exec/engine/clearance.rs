use super::EngineError;
use crate::model::{CacheAge, DockerKind, Target, list_names_to_remove};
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

pub fn find_container_to_force<'cleared>(
    host: &str,
    cleared: &'cleared Cleared,
) -> Result<&'cleared str, EngineError> {
    let id = find_cleared_object(host, cleared, DockerKind::Container)?;
    match cleared.force_permit() {
        Some(permit) if permit.container() == id => Ok(id),
        _ => Err(refuse(id)),
    }
}

pub fn check_reference_is_cleared(cleared: &Cleared, reference: &str) -> Result<(), EngineError> {
    match cleared.target() {
        Target::Docker {
            id, refs, digests, ..
        } if list_names_to_remove(id, refs, digests).contains(&reference) => Ok(()),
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
