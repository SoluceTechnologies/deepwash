use std::collections::BTreeSet;
use std::time::SystemTime;

use super::{EngineError, EngineOps, ImageRemoval};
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
    fn after_removing(label: &str, error: EngineError) -> Self {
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
    let explain = |error| ObjectError::after_removing(id, error);
    match kind {
        DockerKind::Container => match cleared.force_permit() {
            Some(permit) => engine.remove_running_container(permit).map_err(explain)?,
            None => engine.remove_container(&cleared).map_err(explain)?,
        },
        DockerKind::Image => remove_image(engine, &cleared, id, references)?,
        DockerKind::Network => engine.remove_network(&cleared).map_err(explain)?,
        DockerKind::Volume => {
            check_same_volume(engine, id, created.as_deref())?;
            engine.remove_volume(&cleared).map_err(explain)?;
        }
        DockerKind::BuildCache => {
            let label = id.clone();
            let age = cache_limit.and_then(|limit| limit.count_age(SystemTime::now()));
            let unused_for = age.ok_or(Refusal::CacheAgeUnknown { label })?;
            return Ok(Some(engine.prune_cache(&cleared, unused_for)?));
        }
    }
    Ok(None)
}

fn remove_image(
    engine: &dyn EngineOps,
    cleared: &Cleared,
    id: &str,
    references: &BTreeSet<String>,
) -> Result<(), ObjectError> {
    let last_answer = if references.is_empty() {
        remove_reference(engine, cleared, id, id, references)?
    } else {
        remove_every_reference(engine, cleared, id, references)?
    };
    match last_answer {
        ImageRemoval::WholeImage => Ok(()),
        ImageRemoval::OnlyTheName => Err(ObjectError::OnlyNamesRemoved),
    }
}

fn remove_every_reference(
    engine: &dyn EngineOps,
    cleared: &Cleared,
    id: &str,
    references: &BTreeSet<String>,
) -> Result<ImageRemoval, ObjectError> {
    let mut last_answer = ImageRemoval::OnlyTheName;
    for (index, reference) in references.iter().enumerate() {
        let answer = remove_reference(engine, cleared, id, reference, references);
        last_answer = answer.map_err(|cause| {
            if index == 0 {
                return cause;
            }
            ObjectError::PartlyRemoved {
                reference: reference.clone(),
                cause: Box::new(cause),
            }
        })?;
    }
    Ok(last_answer)
}

fn remove_reference(
    engine: &dyn EngineOps,
    cleared: &Cleared,
    id: &str,
    reference: &str,
    shown_references: &BTreeSet<String>,
) -> Result<ImageRemoval, ObjectError> {
    let label = reference.to_string();
    let Some(found) = engine.find_image(reference)? else {
        return Err(Refusal::EngineObjectGone { label }.into());
    };
    let has_new_name = found.tags.iter().any(|tag| !shown_references.contains(tag));
    if found.id != id || has_new_name {
        return Err(Refusal::EngineObjectReplaced { label }.into());
    }
    let answer = engine.remove_image_ref(cleared, reference);
    answer.map_err(|error| ObjectError::after_removing(reference, error))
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
