use std::time::SystemTime;

use super::dates::read_date;
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::Engine;

const NO_TIME: &str = "The engine does not say its time, so nothing is ticked because of its age, and the build cache cannot be emptied by age";

impl Engine {
    pub(super) fn note_engine_time(
        &self,
        notes: &mut Vec<String>,
        cancel: &CancelToken,
    ) -> Result<Option<SystemTime>, EngineError> {
        match self.read_engine_time(cancel) {
            Ok(Some(time)) => Ok(Some(time)),
            Ok(None) => {
                notes.push(NO_TIME.into());
                Ok(None)
            }
            Err(EngineError::Cancelled) => Err(EngineError::Cancelled),
            Err(error) => {
                notes.push(format!("{NO_TIME}: {error}"));
                Ok(None)
            }
        }
    }

    pub(crate) fn read_engine_time(
        &self,
        cancel: &CancelToken,
    ) -> Result<Option<SystemTime>, EngineError> {
        let answer = self.ask(self.limits.listing, cancel, self.client.info())?;
        let written = answer.system_time.unwrap_or_default();
        Ok(read_date(&written).ok().flatten())
    }
}
