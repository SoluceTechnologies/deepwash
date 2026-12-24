use std::collections::{HashMap, HashSet};
use std::future::Future;

use bollard::errors::Error as ClientError;
use bollard::models::ImageSummary;
use bollard::query_parameters::ListImagesOptions;

use super::dates::read_seconds;
use super::facts::{ImageInfo, InUse, read_size};
use crate::exec::EngineError;
use crate::model::{CancelToken, Size};
use crate::providers::docker::{Engine, podman};

const NO_TAG: &str = "<none>:<none>";

impl Engine {
    pub(super) fn list_images(&self, cancel: &CancelToken) -> Result<Vec<ImageInfo>, EngineError> {
        let limit = self.limits.listing;
        let dangling = self.ask(limit, cancel, self.request_images(true))?;
        let dangling: HashSet<String> = dangling.into_iter().map(|image| image.id).collect();
        let images = self.ask(limit, cancel, self.request_images(false))?;
        let describe = |image| self.describe_image(image, &dangling);
        Ok(images.into_iter().map(describe).collect())
    }

    fn request_images(
        &self,
        only_dangling: bool,
    ) -> impl Future<Output = Result<Vec<ImageSummary>, ClientError>> {
        let wanted = HashMap::from([("dangling".to_string(), vec!["true".to_string()])]);
        self.client.list_images(Some(ListImagesOptions {
            filters: only_dangling.then_some(wanted),
            shared_size: !only_dangling,
            ..ListImagesOptions::default()
        }))
    }

    fn describe_image(&self, image: ImageSummary, dangling: &HashSet<String>) -> ImageInfo {
        let mut tags = image.repo_tags;
        tags.retain(|tag| tag != NO_TAG);
        ImageInfo {
            in_use: if image.containers > 0 {
                InUse::Yes
            } else if tags.is_empty() && self.hides_manifest_lists {
                InUse::Unknown
            } else {
                InUse::No
            },
            dangling: tags.is_empty() && dangling.contains(&image.id),
            tags,
            size: read_size(Some(image.size)),
            shared: if podman::computes_shared_size(self.endpoint.kind) {
                read_size(Some(image.shared_size))
            } else {
                Size::Unknown
            },
            created: read_seconds(image.created),
            id: image.id,
        }
    }
}
