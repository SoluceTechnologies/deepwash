use std::collections::{HashMap, HashSet};
use std::future::Future;

use bollard::errors::Error as ClientError;
use bollard::models::ImageSummary;
use bollard::query_parameters::ListImagesOptions;

use super::dates::read_seconds;
use super::facts::{ImageInfo, InUse, read_size};
use super::listed::Listed;
use super::notes::Notes;
use crate::exec::EngineError;
use crate::model::{CancelToken, Size};
use crate::providers::docker::image_names::ImageNames;
use crate::providers::docker::{Engine, podman};

const NO_COMPLETE_LIST: &str = "The complete list of images is not available, so an image that the usual list leaves out cannot be recognised";

#[derive(PartialEq, Eq)]
enum ImageList {
    Dangling,
    Usual,
    Complete,
}

impl Engine {
    pub(super) fn list_images(
        &self,
        cancel: &CancelToken,
    ) -> Result<Vec<Listed<ImageInfo>>, EngineError> {
        let limit = self.limits.listing;
        let dangling = self.ask(limit, cancel, self.request_images(ImageList::Dangling))?;
        let dangling: HashSet<String> = dangling.into_iter().map(|image| image.id).collect();
        let images = self.ask(limit, cancel, self.request_images(ImageList::Usual))?;
        let describe = |image| self.describe_image(image, &dangling);
        Ok(images.into_iter().map(describe).collect())
    }

    pub(super) fn list_every_image(
        &self,
        notes: &mut Notes,
        cancel: &CancelToken,
    ) -> Result<Vec<String>, EngineError> {
        let question = self.request_images(ImageList::Complete);
        match self.ask(self.limits.listing, cancel, question) {
            Ok(images) => Ok(images.into_iter().map(|image| image.id).collect()),
            Err(EngineError::Cancelled) => Err(EngineError::Cancelled),
            Err(error) => {
                notes.tell(format!("{NO_COMPLETE_LIST}: {error}"));
                Ok(Vec::new())
            }
        }
    }

    fn request_images(
        &self,
        list: ImageList,
    ) -> impl Future<Output = Result<Vec<ImageSummary>, ClientError>> {
        let dangling = HashMap::from([("dangling".to_string(), vec!["true".to_string()])]);
        self.client.list_images(Some(ListImagesOptions {
            all: list == ImageList::Complete,
            filters: (list == ImageList::Dangling).then_some(dangling),
            shared_size: list == ImageList::Usual,
            ..ListImagesOptions::default()
        }))
    }

    fn describe_image(&self, image: ImageSummary, dangling: &HashSet<String>) -> Listed<ImageInfo> {
        let names = ImageNames::read(image.repo_tags, image.repo_digests);
        let has_no_tag = names.tags.is_empty();
        let has_no_stored_name = has_no_tag && !names.has_a_digest_among_its_tags;
        let may_serve_a_hidden_list = has_no_tag && self.hides_manifest_lists;
        Listed {
            counted_containers: image.containers.try_into().unwrap_or(0),
            other_users: if may_serve_a_hidden_list {
                InUse::Unknown
            } else {
                InUse::No
            },
            object: ImageInfo {
                in_use: InUse::Unknown,
                used_elsewhere: InUse::Unknown,
                dangling: has_no_stored_name && dangling.contains(&image.id),
                is_stored_by_digest: names.has_a_digest_among_its_tags,
                tags: names.tags,
                digest_names: names.digest_names,
                digests: names.digests,
                size: read_size(Some(image.size)),
                shared: if podman::computes_shared_size(self.endpoint.kind) {
                    read_size(Some(image.shared_size))
                } else {
                    Size::Unknown
                },
                created: read_seconds(image.created),
                id: image.id,
            },
        }
    }
}
