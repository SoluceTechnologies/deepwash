use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use super::engine::Engine;

const MUST_RUN: &str = "DEEPWASH_REAL_DOCKER";
const SOCKET: &str = "DEEPWASH_REAL_DOCKER_SOCKET";
pub const MARKER: &str = "this-engine-may-lose-everything";
const NETWORKS_OF_EVERY_ENGINE: [&str; 4] = ["bridge", "host", "none", "podman"];
const PLACES_OF_USUAL_ENGINES: [&str; 2] = ["/run", "/var/run"];

pub fn find_throwaway_engine() -> Option<Engine> {
    if env::var_os(MUST_RUN).is_none_or(|value| value != "1") {
        println!("NOT RUN: {MUST_RUN} is not 1. Only CI sets it, for an engine made for this test");
        return None;
    }
    let socket = env::var_os(SOCKET).unwrap_or_else(|| panic!("{SOCKET} names no engine"));
    Some(open_throwaway_engine(Path::new(&socket)).unwrap())
}

pub fn open_throwaway_engine(socket: &Path) -> Result<Engine, String> {
    let socket = find_marked_socket(socket)?;
    let engine = Engine::open(&socket);
    let mut networks = engine.list_networks();
    networks.retain(|name| !NETWORKS_OF_EVERY_ENGINE.contains(&name.as_str()));
    let held = [
        ("networks", networks),
        ("containers", engine.list_containers()),
        ("images", engine.list_images(true)),
        ("volumes", engine.list_volumes()),
    ];
    match held.iter().find(|(_, found)| !found.is_empty()) {
        Some((kind, found)) => Err(format!("the engine already holds {kind}: {found:?}")),
        None => Ok(engine),
    }
}

fn find_marked_socket(socket: &Path) -> Result<PathBuf, String> {
    refuse_usual_places(socket)?;
    let real = fs::canonicalize(socket).map_err(|error| format!("{socket:?}: {error}"))?;
    refuse_usual_places(&real)?;
    if !real.with_file_name(MARKER).is_file() {
        return Err(format!("there is no file '{MARKER}' beside {real:?}"));
    }
    Ok(real)
}

fn refuse_usual_places(socket: &Path) -> Result<(), String> {
    let mut usual = PLACES_OF_USUAL_ENGINES.iter();
    if usual.any(|place| socket.starts_with(place)) {
        return Err(format!("{socket:?} is where a usual engine listens"));
    }
    Ok(())
}
