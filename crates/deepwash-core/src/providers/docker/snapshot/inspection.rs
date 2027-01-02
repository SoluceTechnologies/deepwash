use std::time::Duration;

use bollard::errors::Error as ClientError;
use bollard::models::ContainerInspectResponse;
use bollard::query_parameters::InspectContainerOptions;
use futures_util::{StreamExt, TryStreamExt, stream};
use tokio::time::{Instant, timeout_at};

use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::Engine;
use crate::providers::docker::engine::{explain, is_not_found};

const INSPECTED_AT_ONCE: usize = 8;
const EACH_ONE_HAS_ITS_LIMIT: Duration = Duration::MAX;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    Everything,
    UsesOnly,
}

pub enum Inspection {
    Known(Box<ContainerInspectResponse>),
    NotFound,
    Failed,
}

impl Engine {
    pub(super) fn inspect_containers(
        &self,
        ids: Vec<String>,
        depth: Depth,
        end: Instant,
        cancel: &CancelToken,
    ) -> Result<Vec<Inspection>, EngineError> {
        self.wait_for(EACH_ONE_HAS_ITS_LIMIT, cancel, async {
            let inspections = stream::iter(ids.into_iter().map(|id| self.inspect(id, depth, end)));
            inspections.buffered(INSPECTED_AT_ONCE).try_collect().await
        })
    }

    async fn inspect(
        &self,
        id: String,
        depth: Depth,
        end: Instant,
    ) -> Result<Inspection, EngineError> {
        if depth == Depth::UsesOnly {
            return self.inspect_once(&id, false, end).await;
        }
        match self.inspect_once(&id, true, end).await? {
            Inspection::Known(answer) => Ok(Inspection::Known(answer)),
            _ => self.inspect_once(&id, false, end).await,
        }
    }

    async fn inspect_once(
        &self,
        id: &str,
        with_size: bool,
        end: Instant,
    ) -> Result<Inspection, EngineError> {
        let options = InspectContainerOptions { size: with_size };
        let question = self.client.inspect_container(id, Some(options));
        match timeout_at(end, question).await {
            Ok(Ok(answer)) => Ok(Inspection::Known(Box::new(answer))),
            Ok(Err(error)) => self.sort_failure(&error),
            Err(_) => Ok(Inspection::Failed),
        }
    }

    fn sort_failure(&self, error: &ClientError) -> Result<Inspection, EngineError> {
        if is_not_found(error) {
            return Ok(Inspection::NotFound);
        }
        match explain(error, &self.endpoint.host) {
            EngineError::Refused { .. }
            | EngineError::UnexpectedAnswer { .. }
            | EngineError::ConnectionLost { .. } => Ok(Inspection::Failed),
            other => Err(other),
        }
    }
}
