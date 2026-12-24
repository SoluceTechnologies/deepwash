use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::json;
use tempfile::TempDir;

use super::fake_engine::FakeEngine;
use crate::exec::{EngineError, ProbeError, Program};
use crate::model::CancelToken;
use crate::providers::docker::engine::{Engine, TimeLimits};
use crate::providers::docker::standard_sockets::StandardSocket;
use crate::providers::docker::{
    DockerEnv, Endpoint, EndpointError, EndpointRequest, EngineKind, Snapshot, resolve,
};

const SETTINGS: &str = "settings";

pub struct Machine {
    pub folder: TempDir,
    pub environment: DockerEnv,
}

impl Machine {
    pub fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let settings = folder.path().join(SETTINGS);
        let nowhere = make_host(&folder.path().join("nowhere"));
        Self {
            environment: DockerEnv {
                host: None,
                context: None,
                settings_folder: Some(settings.clone()),
                certificate_folder: Some(settings),
                uses_tls: false,
                default_host: nowhere,
                standard_sockets: Vec::new(),
            },
            folder,
        }
    }

    pub fn settings(&self) -> PathBuf {
        self.folder.path().join(SETTINGS)
    }

    pub fn write_settings(&self, content: &str) {
        fs::create_dir_all(self.settings()).unwrap();
        fs::write(self.settings().join("config.json"), content).unwrap();
    }

    pub fn write_context(&self, folder: &str, content: &str) {
        let folder = self.settings().join("contexts").join("meta").join(folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("meta.json"), content).unwrap();
    }

    pub fn add_context(&self, name: &str, host: &str) {
        let folder = format!("folder-{}", count_contexts(&self.settings()));
        self.write_context(&folder, &describe_context(name, host));
    }

    pub fn use_context(&self, name: &str) {
        self.write_settings(&json!({ "currentContext": name }).to_string());
    }

    pub fn add_standard_socket(&mut self, name: &'static str, kind: EngineKind, host: String) {
        let socket = StandardSocket { name, kind, host };
        self.environment.standard_sockets.push(socket);
    }

    pub fn resolve(&self) -> Result<Vec<Endpoint>, EndpointError> {
        resolve(&EndpointRequest::default(), &self.environment)
    }

    pub fn resolve_context(&self, name: &str) -> Result<Vec<Endpoint>, EndpointError> {
        let request = EndpointRequest {
            context: Some(name.into()),
            host: None,
        };
        resolve(&request, &self.environment)
    }

    pub fn resolve_host(&self, host: &str) -> Result<Vec<Endpoint>, EndpointError> {
        let request = EndpointRequest {
            context: None,
            host: Some(host.into()),
        };
        resolve(&request, &self.environment)
    }
}

fn count_contexts(settings: &Path) -> usize {
    fs::read_dir(settings.join("contexts").join("meta")).map_or(0, Iterator::count)
}

pub fn describe_context(name: &str, host: &str) -> String {
    json!({
        "Name": name,
        "Metadata": { "Description": "made up" },
        "Endpoints": { "docker": { "Host": host, "SkipTLSVerify": false } }
    })
    .to_string()
}

#[cfg(unix)]
pub fn make_host(path: &Path) -> String {
    format!("unix://{}", path.to_str().unwrap())
}

#[cfg(windows)]
pub fn make_host(path: &Path) -> String {
    let name = path.to_str().unwrap().replace([':', '\\', '/'], "-");
    format!("npipe:////./pipe/{name}")
}

pub fn name_local_host(name: &str) -> String {
    if cfg!(windows) {
        format!("npipe:////./pipe/{name}")
    } else {
        format!("unix:///made/up/{name}")
    }
}

pub fn list_names(endpoints: &[Endpoint]) -> Vec<&str> {
    let names = endpoints.iter().map(|endpoint| endpoint.name.as_str());
    names.collect()
}

pub fn find_endpoint(host: &str) -> Endpoint {
    let mut endpoints = Machine::new().resolve_host(host).unwrap();
    endpoints.remove(0)
}

pub fn refuse_program(
    _arguments: &[&std::ffi::OsStr],
    _limit: Duration,
    _cancel: &CancelToken,
) -> Result<Vec<u8>, ProbeError> {
    Err(ProbeError::NotInstalled {
        program: Program::Docker,
    })
}

pub const SHORT: Duration = Duration::from_millis(200);
const LONG: Duration = Duration::from_secs(30);

pub fn allow_long_answers() -> TimeLimits {
    TimeLimits {
        opening: LONG,
        listing: LONG,
        inspections: LONG,
        disk_usage: LONG,
        removal: LONG,
        cache_removal: LONG,
    }
}

pub fn connect(server: &FakeEngine) -> Result<Engine, EngineError> {
    connect_with(server, allow_long_answers())
}

pub fn connect_with_limit_for_removals(server: &FakeEngine, limit: Duration) -> Engine {
    let limits = TimeLimits {
        removal: limit,
        cache_removal: limit,
        ..allow_long_answers()
    };
    connect_with(server, limits).unwrap()
}

fn connect_with(server: &FakeEngine, limits: TimeLimits) -> Result<Engine, EngineError> {
    let endpoint = find_endpoint(&server.host);
    let mut engine = Engine::connect_within(&endpoint, limits, &CancelToken::new())?;
    engine.ask_program = refuse_program;
    Ok(engine)
}

pub fn read_snapshot(server: &FakeEngine) -> Result<Snapshot, EngineError> {
    connect(server)?.snapshot(&CancelToken::new())
}

pub fn at_second(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}
