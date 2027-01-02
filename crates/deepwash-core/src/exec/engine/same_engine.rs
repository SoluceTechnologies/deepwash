use super::{EngineOps, ObjectError};
use crate::model::Target;
use crate::safety::Refusal;

pub fn check_still_the_same_engine(
    engine: &dyn EngineOps,
    target: &Target,
) -> Result<(), ObjectError> {
    let current = engine.read_identity()?;
    let Target::Docker { id, .. } = target else {
        return Ok(());
    };
    Ok(check_identity(target, current.as_deref(), id)?)
}

pub fn check_identity(target: &Target, current: Option<&str>, label: &str) -> Result<(), Refusal> {
    let Target::Docker {
        engine_identity, ..
    } = target
    else {
        return Ok(());
    };
    let label = label.to_string();
    match (engine_identity.as_deref(), current) {
        (Some(shown), Some(current)) if shown == current => Ok(()),
        (Some(_), Some(_)) => Err(Refusal::EngineReplaced { label }),
        _ => Err(Refusal::EngineNotIdentified { label }),
    }
}
