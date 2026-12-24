use bollard::{API_DEFAULT_VERSION, Docker};

use super::failure::explain;
use crate::exec::EngineError;
use crate::providers::docker::Endpoint;
use crate::providers::docker::address::Address;
use crate::providers::docker::certificates::Certificates;

const SECONDS_BEYOND_EVERY_LIMIT: u64 = 3_600;

pub fn open_client(endpoint: &Endpoint) -> Result<Docker, EngineError> {
    let host = endpoint.host.as_str();
    match &endpoint.access.address {
        Address::Socket(path) => open_socket(path, host),
        Address::Pipe(_) => open_pipe(host),
        Address::Tcp(_) => open_tcp(host, endpoint.access.certificates.as_ref()),
        Address::Ssh(_) => open_ssh(host),
    }
}

fn open_tcp(host: &str, certificates: Option<&Certificates>) -> Result<Docker, EngineError> {
    let opened = match certificates {
        Some(files) => Docker::connect_with_ssl(
            host,
            &files.key,
            &files.certificate,
            &files.authority,
            SECONDS_BEYOND_EVERY_LIMIT,
            API_DEFAULT_VERSION,
        ),
        None => Docker::connect_with_http(host, SECONDS_BEYOND_EVERY_LIMIT, API_DEFAULT_VERSION),
    };
    opened.map_err(|error| explain(&error, host))
}

#[cfg(unix)]
fn open_socket(path: &str, host: &str) -> Result<Docker, EngineError> {
    std::fs::metadata(path).map_err(|error| explain(&error.into(), host))?;
    Docker::connect_with_unix(host, SECONDS_BEYOND_EVERY_LIMIT, API_DEFAULT_VERSION)
        .map_err(|error| explain(&error, host))
}

#[cfg(windows)]
fn open_pipe(host: &str) -> Result<Docker, EngineError> {
    Docker::connect_with_named_pipe(host, SECONDS_BEYOND_EVERY_LIMIT, API_DEFAULT_VERSION)
        .map_err(|error| explain(&error, host))
}

#[cfg(unix)]
fn open_ssh(host: &str) -> Result<Docker, EngineError> {
    use std::time::Duration;

    use bollard::{KnownHosts, SshOptions};

    use crate::exec::is_ssh_trusted;

    const LONGEST_CONNECTION: Duration = Duration::from_secs(30);
    if !is_ssh_trusted() {
        return refuse(
            host,
            "PATH holds no ssh program, one that belongs to the current folder or project, or an entry that is empty or not a full path. Correct PATH, or run Deepwash from another folder",
        );
    }
    let options = SshOptions::new()
        .with_known_hosts_check(KnownHosts::Strict)
        .with_connect_timeout(LONGEST_CONNECTION)
        .with_channel_acquire_timeout(LONGEST_CONNECTION);
    let version = API_DEFAULT_VERSION;
    Docker::connect_with_ssh_options(host, SECONDS_BEYOND_EVERY_LIMIT, version, options)
        .map_err(|error| explain(&error, host))
}

#[cfg(windows)]
fn open_socket(_path: &str, host: &str) -> Result<Docker, EngineError> {
    refuse(
        host,
        "Windows engines are reached through a named pipe, such as npipe:////./pipe/docker_engine",
    )
}

#[cfg(unix)]
fn open_pipe(host: &str) -> Result<Docker, EngineError> {
    refuse(
        host,
        "named pipes exist on Windows only. Give the address of a socket, such as unix:///var/run/docker.sock",
    )
}

#[cfg(windows)]
fn open_ssh(host: &str) -> Result<Docker, EngineError> {
    refuse(
        host,
        "ssh is available on Linux and macOS only. Use tcp:// with certificates",
    )
}

fn refuse(host: &str, reason: &'static str) -> Result<Docker, EngineError> {
    let host = host.into();
    Err(EngineError::Unsupported { host, reason })
}
