use std::collections::BTreeSet;

use bollard::models::{Mount, MountPoint, MountType};

use super::facts::{MountedImage, keep_filled};
use crate::providers::docker::{EngineKind, podman};

const LENGTH_OF_AN_IDENTIFIER: usize = 64;
const IDENTIFIER_PREFIX: &str = "sha256:";

#[derive(Default)]
pub struct Mounts {
    pub volumes: Option<Vec<String>>,
    pub images: Option<Vec<MountedImage>>,
}

pub fn read_mounts(
    found: Option<Vec<MountPoint>>,
    asked: Option<Vec<Mount>>,
    kind: EngineKind,
) -> Mounts {
    let Some(found) = found else {
        return Mounts::default();
    };
    let mut volumes = Some(BTreeSet::new());
    let mut images = Some(BTreeSet::new());
    for mount in found {
        match mount.typ.as_deref().unwrap_or_default() {
            "bind" | "tmpfs" | "npipe" => {}
            "volume" | "cluster" => add(&mut volumes, keep_filled(mount.name)),
            "image" => {
                let name = podman::name_mounted_image(kind, mount).unwrap_or_default();
                add(&mut images, Some(describe_mounted_image(name)));
            }
            _ => (volumes, images) = (None, None),
        }
    }
    for mount in asked.unwrap_or_default() {
        if mount.typ == Some(MountType::IMAGE) {
            let name = mount.source.unwrap_or_default();
            add(&mut images, Some(describe_mounted_image(name)));
        }
    }
    Mounts {
        volumes: volumes.map(|names| names.into_iter().collect()),
        images: images.map(|images| images.into_iter().collect()),
    }
}

fn add<Used: Ord>(list: &mut Option<BTreeSet<Used>>, used: Option<Used>) {
    match (list.as_mut(), used) {
        (Some(known), Some(used)) => {
            known.insert(used);
        }
        _ => *list = None,
    }
}

fn describe_mounted_image(name: String) -> MountedImage {
    let digits = name.strip_prefix(IDENTIFIER_PREFIX).unwrap_or(&name);
    let is_digit = |character: char| matches!(character, '0'..='9' | 'a'..='f');
    let is_identifier = digits.len() == LENGTH_OF_AN_IDENTIFIER && digits.chars().all(is_digit);
    MountedImage {
        id: is_identifier.then(|| format!("{IDENTIFIER_PREFIX}{digits}")),
        name,
    }
}
