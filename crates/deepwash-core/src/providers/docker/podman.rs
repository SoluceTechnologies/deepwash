use std::path::Path;

use bollard::models::{MountPoint, SystemVersion};

use super::ContainerInfo;
use super::EngineKind::{self, Docker, Podman};
use super::address::Address;
use crate::platform::resolve_path;

const COMPONENT: &str = "Podman Engine";
const DEFAULT_NETWORK: &str = "podman";
const FIRST_VERSION_THAT_COUNTS_MANIFEST_LISTS: u32 = 5;

const MODES_OF_EVERY_ENGINE: [&str; 5] = ["default", "bridge", "host", "none", "nat"];
const MODES_OF_PODMAN: [&str; 3] = ["private", "slirp4netns", "pasta"];
const MODE_OF_ANOTHER_CONTAINER: &str = "container";
const MODE_OF_A_NAMESPACE: &str = "ns";

pub const HIDDEN_MANIFEST_LISTS: &str = "This version of Podman does not say whether a manifest list needs an image without a name, so no such image is known to be unused";

pub fn guess_kind(address: &Address) -> EngineKind {
    let place = match address {
        Address::Socket(path) => {
            let path = Path::new(path);
            let real_path = resolve_path(path).unwrap_or_else(|_| path.into());
            real_path.file_name().unwrap_or_default().to_owned()
        }
        Address::Pipe(path) => path.into(),
        Address::Tcp(_) | Address::Ssh(_) => return Docker,
    };
    if place.to_string_lossy().contains("podman") {
        Podman
    } else {
        Docker
    }
}

pub fn read_kind(version: &SystemVersion) -> EngineKind {
    if find_version_of_podman(version).is_some() {
        Podman
    } else {
        Docker
    }
}

pub fn hides_manifest_lists(version: &SystemVersion) -> bool {
    find_version_of_podman(version).is_some_and(|version| {
        let major = version.split('.').next().unwrap_or_default();
        let major = major.parse::<u32>();
        !major.is_ok_and(|major| major >= FIRST_VERSION_THAT_COUNTS_MANIFEST_LISTS)
    })
}

fn find_version_of_podman(version: &SystemVersion) -> Option<&str> {
    let mut components = version.components.iter().flatten();
    let podman = components.find(|part| part.name == COMPONENT)?;
    Some(&podman.version)
}

pub fn has_lasting_identifier(kind: EngineKind) -> bool {
    kind == Docker
}

pub fn computes_shared_size(kind: EngineKind) -> bool {
    kind == Docker
}

pub fn has_build_cache(kind: EngineKind) -> bool {
    kind == Docker
}

pub fn runs_without_image(kind: EngineKind, container: &ContainerInfo) -> bool {
    kind == Podman && container.image.is_none() && container.image_id.is_none()
}

pub fn name_mounted_image(kind: EngineKind, mount: MountPoint) -> Option<String> {
    match kind {
        Docker => mount.name,
        Podman => mount.source,
    }
}

pub fn is_default_network(kind: EngineKind, name: &str) -> bool {
    kind == Podman && name == DEFAULT_NETWORK
}

pub fn is_mode_without_a_network(kind: EngineKind, written: &str) -> bool {
    match written.split_once(':') {
        Some((mode, _)) if kind == Podman => {
            mode == MODE_OF_ANOTHER_CONTAINER
                || mode == MODE_OF_A_NAMESPACE
                || MODES_OF_PODMAN.contains(&mode)
        }
        Some((mode, _)) => mode == MODE_OF_ANOTHER_CONTAINER,
        None => {
            MODES_OF_EVERY_ENGINE.contains(&written)
                || (kind == Podman && MODES_OF_PODMAN.contains(&written))
        }
    }
}
