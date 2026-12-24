use std::path::Path;

use bollard::models::{MountPoint, SystemVersion};

use super::ContainerInfo;
use super::EngineKind::{self, Docker, Podman};
use super::address::Address;
use crate::platform::resolve_path;

const COMPONENT: &str = "Podman Engine";
const DEFAULT_NETWORK: &str = "podman";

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
    let components = version.components.iter().flatten();
    if components.into_iter().any(|part| part.name == COMPONENT) {
        Podman
    } else {
        Docker
    }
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
