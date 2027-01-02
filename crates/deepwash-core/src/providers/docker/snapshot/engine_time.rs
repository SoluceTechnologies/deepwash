use std::time::SystemTime;

use super::dates::read_date;
use super::notes::Notes;
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::Engine;
use crate::providers::docker::engine::read_identity;

const NO_TIME: &str = "The engine does not say its time, so nothing is selected because of its age, and the build cache cannot be emptied by age";

impl Engine {
    pub(super) fn note_engine_time(
        &self,
        notes: &mut Notes,
        cancel: &CancelToken,
    ) -> Result<Option<SystemTime>, EngineError> {
        match self.read_engine_time(cancel) {
            Ok(Some(time)) => Ok(Some(time)),
            Ok(None) => {
                notes.tell(NO_TIME);
                Ok(None)
            }
            Err(error @ (EngineError::Cancelled | EngineError::Replaced { .. })) => Err(error),
            Err(error) => {
                notes.tell(format!("{NO_TIME}: {error}"));
                Ok(None)
            }
        }
    }

    pub(crate) fn read_engine_time(
        &self,
        cancel: &CancelToken,
    ) -> Result<Option<SystemTime>, EngineError> {
        let info = self.ask(self.limits.listing, cancel, self.client.info())?;
        let current = read_identity(self.endpoint.kind, &info);
        if current.is_some() && self.identity.is_some() && current != self.identity {
            let host = self.endpoint.host.clone();
            return Err(EngineError::Replaced { host });
        }
        let written = info.system_time.unwrap_or_default();
        Ok(read_date(&written).ok().flatten())
    }

    pub(crate) fn ask_identity(&self) -> Result<Option<String>, EngineError> {
        let question = self.client.info();
        let info = self.ask(self.limits.listing, &CancelToken::new(), question)?;
        Ok(read_identity(self.endpoint.kind, &info))
    }
}
