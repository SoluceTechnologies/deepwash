use std::collections::BTreeMap;

use bollard::query_parameters::ListContainersOptions;
use tokio::time::Instant;

use super::describe_container::{Described, describe_listed};
use super::inspection::{Depth, Inspection};
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::Engine;

impl Engine {
    pub(super) fn list_containers(
        &self,
        depth: Depth,
        cancel: &CancelToken,
    ) -> Result<Vec<Described>, EngineError> {
        let listed = self.request_containers(cancel)?;
        let end = Instant::now() + self.limits.inspections;
        let inspected = self.inspect_and_complete(listed, depth, end, cancel)?;
        let listed_again = self.request_containers(cancel)?;
        let identify = |container: Described| (container.info.id.clone(), container);
        let mut present: BTreeMap<String, Described> =
            listed_again.into_iter().map(identify).collect();
        let mut containers = Vec::with_capacity(inspected.len());
        for (mut container, was_found) in inspected {
            let found_again = present.remove(&container.info.id);
            let is_gone = found_again.is_none() && !was_found;
            if let Some(again) = found_again {
                container.unite(again);
            }
            if !is_gone {
                containers.push(container);
            }
        }
        let new = present.into_values().collect();
        let new = self.inspect_and_complete(new, depth, end, cancel)?;
        containers.extend(new.into_iter().map(|(container, _)| container));
        Ok(containers)
    }

    fn inspect_and_complete(
        &self,
        listed: Vec<Described>,
        depth: Depth,
        end: Instant,
        cancel: &CancelToken,
    ) -> Result<Vec<(Described, bool)>, EngineError> {
        let ids = listed.iter().map(|container| container.info.id.clone());
        let inspections = self.inspect_containers(ids.collect(), depth, end, cancel)?;
        let complete = |(mut container, inspection): (Described, Inspection)| match inspection {
            Inspection::Known(answer) => {
                container.complete(*answer, self.endpoint.kind);
                (container, true)
            }
            Inspection::NotFound => (container, false),
            Inspection::Failed => (container, true),
        };
        Ok(listed.into_iter().zip(inspections).map(complete).collect())
    }

    fn request_containers(&self, cancel: &CancelToken) -> Result<Vec<Described>, EngineError> {
        let question = self.client.list_containers(Some(ListContainersOptions {
            all: true,
            ..ListContainersOptions::default()
        }));
        let containers = self.ask(self.limits.listing, cancel, question)?;
        let describe = |container| describe_listed(container, self.endpoint.kind);
        containers.into_iter().map(describe).collect()
    }
}
