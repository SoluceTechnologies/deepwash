use std::future::Future;

use bollard::errors::Error as ClientError;
use bollard::models::ContainerInspectResponse;
use bollard::query_parameters::{InspectContainerOptions, InspectImageOptions};

use super::describe_container::{read_known_date, read_state};
use super::facts::{ContainerState, keep_filled};
use crate::exec::{EngineError, FoundImage, FoundVolume};
use crate::model::CancelToken;
use crate::providers::docker::Engine;
use crate::providers::docker::engine::{explain, is_not_found};
use crate::providers::docker::image_names::ImageNames;
use crate::safety::LiveState;

impl Engine {
    pub(crate) fn read_container_state(&self, id: &str) -> Result<LiveState, EngineError> {
        let options = InspectContainerOptions { size: false };
        let found = self.find(self.client.inspect_container(id, Some(options)))?;
        Ok(found.map_or(LiveState::Gone, |answer| judge_container(id, answer)))
    }

    pub(crate) fn read_image(&self, name_or_id: &str) -> Result<Option<FoundImage>, EngineError> {
        let Some(found) = self.find(
            self.client
                .inspect_image(name_or_id, None::<InspectImageOptions>),
        )?
        else {
            return Ok(None);
        };
        let id = keep_filled(found.id).ok_or_else(|| EngineError::UnexpectedAnswer {
            message: "an image has no identifier".into(),
        })?;
        let digests = found.repo_digests.unwrap_or_default();
        let names = ImageNames::read(found.repo_tags.unwrap_or_default(), digests);
        Ok(Some(FoundImage {
            id,
            tags: names.tags,
            digests: names.digests,
        }))
    }

    pub(crate) fn read_volume(&self, name: &str) -> Result<Option<FoundVolume>, EngineError> {
        let found = self.find(self.client.inspect_volume(name))?;
        let found = found.filter(|volume| volume.name == name);
        Ok(found.map(|volume| FoundVolume {
            created: keep_filled(volume.created_at),
        }))
    }

    fn find<Answer>(
        &self,
        question: impl Future<Output = Result<Answer, ClientError>>,
    ) -> Result<Option<Answer>, EngineError> {
        let host = &self.endpoint.host;
        self.wait_for(self.limits.listing, &CancelToken::new(), async {
            match question.await {
                Ok(answer) => Ok(Some(answer)),
                Err(error) if is_not_found(&error) => Ok(None),
                Err(error) => Err(explain(&error, host)),
            }
        })
    }
}

fn judge_container(id: &str, answer: ContainerInspectResponse) -> LiveState {
    let found = answer.state.unwrap_or_default();
    if answer.id.as_deref() != Some(id) {
        return LiveState::Unclear;
    }
    if [found.running, found.paused, found.restarting].contains(&Some(true)) {
        return LiveState::Running;
    }
    let state = found.status.as_ref();
    let state = state.map_or(ContainerState::Unknown, |state| read_state(state.as_ref()));
    match state {
        ContainerState::Running | ContainerState::Paused | ContainerState::Restarting => {
            LiveState::Running
        }
        ContainerState::Removing => LiveState::BeingRemoved,
        ContainerState::Unknown => LiveState::Unclear,
        ContainerState::Created | ContainerState::Exited | ContainerState::Dead => {
            let started = read_known_date(found.started_at);
            let finished = read_known_date(found.finished_at);
            LiveState::Stopped(state.describe_last_run(started, finished))
        }
    }
}
