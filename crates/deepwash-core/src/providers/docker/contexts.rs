use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::EndpointError;
use super::certificates::Certificates;
use crate::platform::open_ordinary_file;

const SETTINGS_FILE: &str = "config.json";
const DESCRIPTION_FILE: &str = "meta.json";

#[derive(Debug)]
pub struct Context {
    pub host: String,
    pub skips_server_check: bool,
    pub certificates: Option<Certificates>,
}

#[derive(Deserialize)]
struct Settings {
    #[serde(rename = "currentContext")]
    current_context: Option<String>,
}

#[derive(Deserialize)]
struct Description {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Endpoints")]
    endpoints: DescribedEndpoints,
}

#[derive(Deserialize)]
struct DescribedEndpoints {
    docker: Option<DescribedEngine>,
}

#[derive(Deserialize)]
struct DescribedEngine {
    #[serde(rename = "Host", default)]
    host: String,
    #[serde(rename = "SkipTLSVerify", default)]
    skips_server_check: bool,
}

pub fn read_current_context(settings: &Path) -> Result<Option<String>, EndpointError> {
    let file = settings.join(SETTINGS_FILE);
    let settings: Option<Settings> = read_json(&file)?;
    let name = settings.and_then(|settings| settings.current_context);
    Ok(name.filter(|name| !name.is_empty()))
}

pub fn find_context(settings: Option<&Path>, name: &str) -> Result<Context, EndpointError> {
    let unknown = || EndpointError::UnknownContext { name: name.into() };
    let contexts = settings.ok_or_else(unknown)?.join("contexts");
    let mut found = Vec::new();
    let mut damaged = None;
    for folder in list_folders(&contexts.join("meta"))? {
        match read_json::<Description>(&folder.join(DESCRIPTION_FILE)) {
            Ok(Some(description)) if description.name == name => found.push((folder, description)),
            Ok(_) => {}
            Err(error) => damaged = Some(error),
        }
    }
    let refuse = |reason| {
        let name = name.into();
        EndpointError::UnusableContext { name, reason }
    };
    let Some((folder, description)) = found.pop() else {
        return Err(damaged.unwrap_or_else(unknown));
    };
    if !found.is_empty() {
        return Err(refuse("several files describe it. Create it again"));
    }
    let Some(engine) = description.endpoints.docker else {
        return Err(refuse("it describes no Docker engine"));
    };
    Ok(Context {
        host: engine.host,
        skips_server_check: engine.skips_server_check,
        certificates: find_certificates(&contexts, &folder),
    })
}

fn find_certificates(contexts: &Path, description_folder: &Path) -> Option<Certificates> {
    let folder = contexts.join("tls").join(description_folder.file_name()?);
    let folder = folder.join("docker");
    folder.is_dir().then(|| Certificates::inside(&folder))
}

fn list_folders(parent: &Path) -> Result<Vec<PathBuf>, EndpointError> {
    let entries = match fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(describe_failure(parent, &error)),
    };
    let paths = entries.map(|entry| entry.map(|entry| entry.path()));
    paths
        .collect::<io::Result<_>>()
        .map_err(|error| describe_failure(parent, &error))
}

fn read_json<Content: DeserializeOwned>(file: &Path) -> Result<Option<Content>, EndpointError> {
    match read_whole(file) {
        Ok(content) => serde_json::from_slice(&content)
            .map(Some)
            .map_err(|error| describe_failure(file, &error)),
        Err(error) if is_missing(&error) => Ok(None),
        Err(error) => Err(describe_failure(file, &error)),
    }
}

fn read_whole(file: &Path) -> io::Result<Vec<u8>> {
    let mut content = Vec::new();
    open_ordinary_file(file)?.read_to_end(&mut content)?;
    Ok(content)
}

fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

fn describe_failure(path: &Path, error: &dyn std::error::Error) -> EndpointError {
    EndpointError::UnreadableSettings {
        path: path.into(),
        message: error.to_string(),
    }
}
