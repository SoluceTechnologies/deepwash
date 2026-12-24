use bollard::models::{Mount, MountPoint, MountType};

use super::folders::SEPARATORS;
use super::uses::ContainerUses;
use crate::providers::docker::{EngineKind, podman};

const LENGTH_OF_A_DRIVE: usize = 2;

pub fn read_mounts(uses: &mut ContainerUses, mounts: Option<Vec<MountPoint>>, kind: EngineKind) {
    let Some(mounts) = mounts else {
        return;
    };
    uses.volumes.answer();
    uses.folders.answer();
    uses.mounted_images.answer();
    for mount in mounts {
        match mount.typ.as_deref().unwrap_or_default() {
            "tmpfs" | "npipe" => {}
            "bind" => uses.folders.add([mount.source]),
            "volume" | "cluster" => uses.volumes.add([mount.name]),
            "image" => uses
                .mounted_images
                .add([podman::name_mounted_image(kind, mount)]),
            _ => doubt_every_mount(uses),
        }
    }
}

pub fn read_asked_mounts(uses: &mut ContainerUses, mounts: Option<Vec<Mount>>) {
    for mount in mounts.unwrap_or_default() {
        let has_a_source = mount.source.as_ref().is_some_and(|name| !name.is_empty());
        match mount.typ {
            Some(MountType::TMPFS | MountType::NPIPE | MountType::CLUSTER) => {}
            Some(MountType::BIND) => uses.folders.add([mount.source]),
            Some(MountType::IMAGE) => uses.mounted_images.add([mount.source]),
            Some(MountType::VOLUME) if has_a_source => uses.volumes.add([mount.source]),
            Some(MountType::VOLUME) => {}
            None => doubt_every_mount(uses),
        }
    }
}

pub fn read_binds(uses: &mut ContainerUses, binds: Option<Vec<String>>) {
    for bind in binds.unwrap_or_default() {
        let has_a_drive = has_a_drive_letter(&bind);
        let after_the_drive = if has_a_drive { LENGTH_OF_A_DRIVE } else { 0 };
        let Some(length) = bind[after_the_drive..].find(':') else {
            continue;
        };
        let source = &bind[..after_the_drive + length];
        let is_a_folder = has_a_drive || source.starts_with(SEPARATORS);
        let used = if is_a_folder {
            &mut uses.folders
        } else {
            &mut uses.volumes
        };
        used.add([Some(source.into())]);
    }
}

fn has_a_drive_letter(path: &str) -> bool {
    let is_separator = |byte: &u8| SEPARATORS.contains(&char::from(*byte));
    match path.as_bytes() {
        [letter, b':', after, ..] => letter.is_ascii_alphabetic() && is_separator(after),
        _ => false,
    }
}

fn doubt_every_mount(uses: &mut ContainerUses) {
    uses.volumes.doubt();
    uses.mounted_images.doubt();
}
