use std::env;
use std::path::PathBuf;

use super::standard_sockets::{
    DEFAULT_HOST, Folders, HOST_THAT_NOBODY_SERVES, OF_THIS_SYSTEM, StandardSocket,
    list_standard_sockets,
};
use crate::platform::VariableLookup;

const HOME_VARIABLE: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
const NO_USUAL_ENGINES: &str = "DEEPWASH_NO_USUAL_ENGINES";
const SETTINGS_FOLDER: &str = ".docker";

#[derive(Debug, Clone)]
pub struct DockerEnv {
    pub(super) host: Option<String>,
    pub(super) context: Option<String>,
    pub(super) settings_folder: Option<PathBuf>,
    pub(super) certificate_folder: Option<PathBuf>,
    pub(super) uses_tls: bool,
    pub(super) default_host: String,
    pub(super) standard_sockets: Vec<StandardSocket>,
}

impl DockerEnv {
    pub fn from_env() -> Self {
        Self::read(&|name| env::var_os(name))
    }

    pub(super) fn read(variables: VariableLookup) -> Self {
        let read = |name: &str| variables(name).filter(|value| !value.is_empty());
        let read_text = |name: &str| read(name).map(|value| value.to_string_lossy().into_owned());
        let read_folder = |name: &str| read(name).map(PathBuf::from);
        let home = read_folder(HOME_VARIABLE);
        let settings_folder = read_folder("DOCKER_CONFIG")
            .or_else(|| home.as_ref().map(|home| home.join(SETTINGS_FOLDER)));
        let folders = Folders {
            home,
            runtime: read_folder("XDG_RUNTIME_DIR"),
            temporary: read_folder("TMPDIR"),
        };
        let (default_host, standard_sockets) = if read(NO_USUAL_ENGINES).is_some() {
            (HOST_THAT_NOBODY_SERVES, Vec::new())
        } else {
            let sockets = list_standard_sockets(OF_THIS_SYSTEM, &folders);
            (DEFAULT_HOST, sockets)
        };
        Self {
            host: read_text("DOCKER_HOST"),
            context: read_text("DOCKER_CONTEXT"),
            certificate_folder: read_folder("DOCKER_CERT_PATH").or(settings_folder.clone()),
            settings_folder,
            uses_tls: read("DOCKER_TLS_VERIFY").or(read("DOCKER_TLS")).is_some(),
            default_host: default_host.into(),
            standard_sockets,
        }
    }
}
