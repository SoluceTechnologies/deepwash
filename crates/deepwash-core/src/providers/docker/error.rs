use std::path::PathBuf;

use crate::sanitize::{clean_text, hide_credentials};

pub(super) const DEFAULT_CONTEXT: &str = "default";

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EndpointError {
    #[error(
        "the container engine '{}' is at '{}', which is not a socket of this computer, so it was not contacted. To use it all the same, run 'deepwash docker {}'",
        clean_text(.name.as_ref()),
        clean_text(.host.as_ref()),
        suggest_option(.name, .host)
    )]
    RemoteNotNamed { name: String, host: String },
    #[error(
        "the Docker context '{}' does not exist. List them with 'docker context ls'",
        clean_text(hide_credentials(.name).as_ref())
    )]
    UnknownContext { name: String },
    #[error(
        "the Docker context '{}' cannot be used: {reason}",
        clean_text(.name.as_ref())
    )]
    UnusableContext { name: String, reason: &'static str },
    #[error(
        "'{}' cannot be read, so the chosen container engine is not known: {}. Correct it, or name an engine with 'deepwash docker --host ADDRESS'",
        clean_text(.path.as_ref()),
        clean_text(.message.as_ref())
    )]
    UnreadableSettings { path: PathBuf, message: String },
    #[error(
        "{} an address of a container engine. Write unix:///full/path (Linux and macOS), npipe:////./pipe/name (Windows), tcp://server:port or ssh://user@server",
        name_origin(&clean_text(hide_credentials(.host).as_ref()), *.is_from_the_variable)
    )]
    InvalidAddress {
        host: String,
        is_from_the_variable: bool,
    },
    #[error(
        "DOCKER_TLS_VERIFY or DOCKER_TLS is set, but no folder with certificates is known. Give it in DOCKER_CERT_PATH"
    )]
    NoCertificateFolder,
    #[error("--context and --host both name a container engine. Give only one of them")]
    ContextAndHost,
    #[error(
        "no container engine was found. Start Docker or Podman, or give its address with 'deepwash docker --host ADDRESS'"
    )]
    NoneFound,
}

fn suggest_option(name: &str, host: &str) -> String {
    let option = if name == DEFAULT_CONTEXT {
        format!("--host {host}")
    } else {
        format!("--context {name}")
    };
    clean_text(option.as_ref())
}

fn name_origin(host: &str, is_from_the_variable: bool) -> String {
    if is_from_the_variable {
        format!("DOCKER_HOST is set to '{host}', which is not")
    } else {
        format!("'{host}' is not")
    }
}
