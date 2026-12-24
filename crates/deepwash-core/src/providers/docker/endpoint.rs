use std::path::Path;

use super::address::Address;
use super::certificates::Certificates;
use crate::platform::{can_be_a_socket_address, resolve_path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineKind {
    Docker,
    Podman,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EndpointRequest {
    pub context: Option<String>,
    pub host: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub name: String,
    pub host: String,
    pub kind: EngineKind,
    pub local: bool,
    pub(super) access: Access,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Access {
    pub address: Address,
    pub certificates: Option<Certificates>,
}

impl Endpoint {
    pub(super) fn follow_links(&self) -> Self {
        let mut endpoint = self.clone();
        if let Address::Socket(path) = &mut endpoint.access.address
            && let Ok(real_path) = resolve_path(Path::new(path))
            && can_be_a_socket_address(&real_path)
            && let Some(real_path) = real_path.to_str()
        {
            *path = real_path.into();
        }
        endpoint
    }
}
