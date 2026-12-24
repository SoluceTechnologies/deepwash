use std::collections::HashSet;

use bollard::models::ContainerSummary;
use bollard::query_parameters::ListContainersOptions;

use super::describe_container::{complete, describe_listed};
use super::facts::{ContainerInfo, keep_filled};
use super::inspection::Inspection;
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::Engine;

impl Engine {
    pub(super) fn list_containers(
        &self,
        cancel: &CancelToken,
    ) -> Result<Vec<ContainerInfo>, EngineError> {
        let kind = self.endpoint.kind;
        let listed: Vec<ContainerInfo> = self
            .request_containers(cancel)?
            .into_iter()
            .map(|container| describe_listed(container, kind))
            .collect::<Result<_, _>>()?;
        let inspections = self.inspect_containers(&listed, cancel)?;
        let is_not_found = |inspection: &Inspection| matches!(inspection, Inspection::NotFound);
        let gone = if inspections.iter().any(is_not_found) {
            self.list_gone_containers(&listed, cancel)?
        } else {
            HashSet::new()
        };
        let mut containers = Vec::with_capacity(listed.len());
        for (container, inspection) in listed.into_iter().zip(inspections) {
            match inspection {
                Inspection::Known(answer) => containers.push(complete(container, *answer, kind)),
                Inspection::NotFound if gone.contains(&container.id) => {}
                Inspection::NotFound | Inspection::Failed => containers.push(container),
            }
        }
        Ok(containers)
    }

    fn list_gone_containers(
        &self,
        listed: &[ContainerInfo],
        cancel: &CancelToken,
    ) -> Result<HashSet<String>, EngineError> {
        let present = self.request_containers(cancel)?;
        let present: HashSet<String> = present
            .into_iter()
            .filter_map(|container| keep_filled(container.id))
            .collect();
        let listed = listed.iter().map(|container| container.id.clone());
        Ok(listed.filter(|id| !present.contains(id)).collect())
    }

    fn request_containers(
        &self,
        cancel: &CancelToken,
    ) -> Result<Vec<ContainerSummary>, EngineError> {
        let question = self.client.list_containers(Some(ListContainersOptions {
            all: true,
            ..ListContainersOptions::default()
        }));
        self.ask(self.limits.listing, cancel, question)
    }
}
