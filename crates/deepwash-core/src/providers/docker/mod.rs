mod address;
mod certificates;
mod contexts;
mod endpoint;
mod engine;
mod environment;
mod error;
pub mod plan;
mod podman;
mod resolve;
mod same_place;
mod snapshot;
mod standard_sockets;

pub use endpoint::{Endpoint, EndpointRequest, EngineKind};
pub use engine::{Engine, keep_distinct_engines};
pub use environment::DockerEnv;
pub use error::EndpointError;
pub use resolve::resolve;
pub use snapshot::{
    CacheInfo, ContainerInfo, ContainerState, ImageInfo, InUse, MountedImage, NetworkInfo,
    Snapshot, UnclearContainers, UnclearOfEachKind, UsedNames, VolumeInfo,
};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests create settings and sockets in their own temporary folders"
)]
mod tests;
