use std::time::Duration;

use bollard::errors::Error as ClientError;
use bollard::models::ContainerInspectResponse;
use bollard::query_parameters::InspectContainerOptions;
use futures_util::{StreamExt, TryStreamExt, stream};
use tokio::time::{Instant, timeout_at};

use super::facts::ContainerInfo;
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::Engine;
use crate::providers::docker::engine::{explain, is_gone};

const INSPECTED_AT_ONCE: usize = 8;
const EACH_ONE_HAS_ITS_LIMIT: Duration = Duration::MAX;

pub enum Inspection {
    Known(Box<ContainerInspectResponse>),
    Gone,
    Failed,
}

impl Engine {
    pub(super) fn inspect_containers(
        &self,
        containers: &[ContainerInfo],
        cancel: &CancelToken,
    ) -> Result<Vec<Inspection>, EngineError> {
        self.wait_for(EACH_ONE_HAS_ITS_LIMIT, cancel, async {
            let end = Instant::now() + self.limits.inspections;
            let inspect = |container: &ContainerInfo| self.inspect(container.id.clone(), end);
            let inspections = stream::iter(containers.iter().map(inspect));
            inspections.buffered(INSPECTED_AT_ONCE).try_collect().await
        })
    }

    async fn inspect(&self, id: String, end: Instant) -> Result<Inspection, EngineError> {
        let options = InspectContainerOptions { size: true };
        let question = self.client.inspect_container(&id, Some(options));
        match timeout_at(end, question).await {
            Ok(Ok(answer)) => Ok(Inspection::Known(Box::new(answer))),
            Ok(Err(error)) => self.sort_failure(&error),
            Err(_) => Ok(Inspection::Failed),
        }
    }

    fn sort_failure(&self, error: &ClientError) -> Result<Inspection, EngineError> {
        if is_gone(error) {
            return Ok(Inspection::Gone);
        }
        match explain(error, &self.endpoint.host) {
            EngineError::Refused { .. } | EngineError::UnexpectedAnswer { .. } => {
                Ok(Inspection::Failed)
            }
            other => Err(other),
        }
    }
}
