use super::EngineError;

pub fn check_name(name: &str) -> Result<(), EngineError> {
    let leads_elsewhere = |part: &str| part == "." || part == "..";
    if name.is_empty() || name.split('/').any(leads_elsewhere) {
        return Err(EngineError::UnusableName { name: name.into() });
    }
    Ok(())
}
