use super::address::Address;
use super::certificates::Certificates;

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
