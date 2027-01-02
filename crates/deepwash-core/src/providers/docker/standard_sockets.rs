use std::path::PathBuf;

use super::EngineKind::{self, Docker, Podman};
use Place::{Fixed, InHome, InRuntimeFolder, InTemporaryFolder};

pub const DEFAULT_HOST: &str = if cfg!(windows) {
    "npipe:////./pipe/docker_engine"
} else {
    "unix:///var/run/docker.sock"
};

pub const HOST_THAT_NOBODY_SERVES: &str = if cfg!(windows) {
    "npipe:////./pipe/deepwash-looks-in-no-usual-place"
} else {
    "unix:///deepwash-looks-in-no-usual-place"
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandardSocket {
    pub name: &'static str,
    pub kind: EngineKind,
    pub host: String,
}

pub struct Folders {
    pub home: Option<PathBuf>,
    pub runtime: Option<PathBuf>,
    pub temporary: Option<PathBuf>,
}

#[derive(Clone, Copy)]
pub enum Place {
    Fixed(&'static str),
    InHome(&'static [&'static str]),
    InRuntimeFolder(&'static [&'static str]),
    InTemporaryFolder(&'static [&'static str]),
}

type Row = (&'static str, EngineKind, Place);

pub const LINUX: &[Row] = &[
    ("docker", Docker, Fixed("unix:///var/run/docker.sock")),
    ("docker-rootless", Docker, InRuntimeFolder(&["docker.sock"])),
    (
        "docker-desktop",
        Docker,
        InHome(&[".docker", "desktop", "docker.sock"]),
    ),
    (
        "colima",
        Docker,
        InHome(&[".colima", "default", "docker.sock"]),
    ),
    (
        "podman",
        Podman,
        InRuntimeFolder(&["podman", "podman.sock"]),
    ),
    (
        "podman-system",
        Podman,
        Fixed("unix:///run/podman/podman.sock"),
    ),
];

pub const MACOS: &[Row] = &[
    ("docker", Docker, Fixed("unix:///var/run/docker.sock")),
    (
        "docker-desktop",
        Docker,
        InHome(&[".docker", "run", "docker.sock"]),
    ),
    (
        "orbstack",
        Docker,
        InHome(&[".orbstack", "run", "docker.sock"]),
    ),
    (
        "colima",
        Docker,
        InHome(&[".colima", "default", "docker.sock"]),
    ),
    (
        "podman",
        Podman,
        InTemporaryFolder(&["podman", "podman-machine-default-api.sock"]),
    ),
];

pub const WINDOWS: &[Row] = &[
    ("docker", Docker, Fixed("npipe:////./pipe/docker_engine")),
    (
        "docker-desktop",
        Docker,
        Fixed("npipe:////./pipe/dockerDesktopLinuxEngine"),
    ),
    (
        "podman",
        Podman,
        Fixed("npipe:////./pipe/podman-machine-default"),
    ),
];

pub const OF_THIS_SYSTEM: &[Row] = if cfg!(windows) {
    WINDOWS
} else if cfg!(target_os = "macos") {
    MACOS
} else {
    LINUX
};

pub fn list_standard_sockets(rows: &[Row], folders: &Folders) -> Vec<StandardSocket> {
    let complete = |(name, kind, place): &Row| {
        let host = complete_host(*place, folders)?;
        Some(StandardSocket {
            name,
            kind: *kind,
            host,
        })
    };
    rows.iter().filter_map(complete).collect()
}

fn complete_host(place: Place, folders: &Folders) -> Option<String> {
    let (folder, names) = match place {
        Fixed(host) => return Some(host.into()),
        InHome(names) => (&folders.home, names),
        InRuntimeFolder(names) => (&folders.runtime, names),
        InTemporaryFolder(names) => (&folders.temporary, names),
    };
    let mut path = folder.clone()?;
    path.extend(names);
    Some(format!("unix://{}", path.to_str()?))
}
