use bollard::models::{Volume, VolumeScopeEnum};
use bollard::query_parameters::ListVolumesOptions;

use super::dates::read_date;
use super::facts::{InUse, VolumeInfo, keep_filled};
use super::listed::Listed;
use crate::exec::EngineError;
use crate::model::{CancelToken, Size};
use crate::providers::docker::Engine;
use crate::sanitize::clean_text;

const ANONYMOUS_LABEL: &str = "com.docker.volume.anonymous";
const LENGTH_OF_A_GENERATED_NAME: usize = 64;

impl Engine {
    pub(super) fn list_volumes(
        &self,
        notes: &mut Vec<String>,
        cancel: &CancelToken,
    ) -> Result<Vec<Listed<VolumeInfo>>, EngineError> {
        let question = self.client.list_volumes(None::<ListVolumesOptions>);
        let answer = self.ask(self.limits.listing, cancel, question)?;
        for warning in answer.warnings.unwrap_or_default() {
            let warning = clean_text(warning.as_ref());
            notes.push(format!("The list of volumes may be incomplete: {warning}"));
        }
        let volumes = answer.volumes.unwrap_or_default();
        Ok(volumes.into_iter().map(describe_volume).collect())
    }
}

fn describe_volume(volume: Volume) -> Listed<VolumeInfo> {
    let created = keep_filled(volume.created_at);
    let may_serve_other_computers =
        volume.cluster_volume.is_some() || volume.scope == Some(VolumeScopeEnum::GLOBAL);
    let object = VolumeInfo {
        folder: keep_filled(Some(volume.mountpoint)),
        anonymous: volume.labels.contains_key(ANONYMOUS_LABEL) || is_generated(&volume.name),
        name: volume.name,
        in_use: InUse::Unknown,
        used_elsewhere: InUse::Unknown,
        size: Size::Unknown,
        created_at: created
            .as_deref()
            .and_then(|date| read_date(date).ok().flatten()),
        created,
    };
    Listed {
        object,
        counted_containers: 0,
        other_users: if may_serve_other_computers {
            InUse::Unknown
        } else {
            InUse::No
        },
    }
}

fn is_generated(name: &str) -> bool {
    let is_generated_character =
        |character: char| character.is_ascii_digit() || ('a'..='f').contains(&character);
    name.len() == LENGTH_OF_A_GENERATED_NAME && name.chars().all(is_generated_character)
}
