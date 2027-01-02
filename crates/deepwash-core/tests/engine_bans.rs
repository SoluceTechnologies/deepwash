use std::fs;
use std::path::{Path, PathBuf};

const METHODS_THAT_CHANGE_AN_ENGINE: [&str; 64] = [
    "attach_container",
    "attach_container_websocket",
    "build_image",
    "build_image_with_session_providers",
    "cancel_build",
    "commit_container",
    "connect_network",
    "create_checkpoint",
    "create_config",
    "create_container",
    "create_exec",
    "create_image",
    "create_network",
    "create_plugin",
    "create_secret",
    "create_service",
    "create_volume",
    "delete_checkpoint",
    "delete_config",
    "delete_node",
    "delete_secret",
    "delete_service",
    "disable_plugin",
    "disconnect_network",
    "enable_plugin",
    "import_image",
    "import_image_stream",
    "init_swarm",
    "install_plugin",
    "join_swarm",
    "kill_container",
    "leave_swarm",
    "pause_container",
    "prune_build",
    "prune_containers",
    "prune_images",
    "prune_networks",
    "prune_volumes",
    "push_image",
    "push_plugin",
    "remove_container",
    "remove_image",
    "remove_network",
    "remove_plugin",
    "remove_volume",
    "rename_container",
    "resize_container_tty",
    "resize_exec",
    "restart_container",
    "set_plugin_config",
    "start_container",
    "start_exec",
    "stop_container",
    "tag_image",
    "unpause_container",
    "update_config",
    "update_container",
    "update_node",
    "update_secret",
    "update_service",
    "update_swarm",
    "upgrade_plugin",
    "upload_to_container",
    "upload_to_container_streaming",
];

#[test]
fn every_client_method_that_changes_an_engine_is_banned() {
    let settings = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../clippy.toml");
    let settings = fs::read_to_string(settings).unwrap();
    let is_allowed = |method: &&&str| {
        let row = format!("\"bollard::Docker::{method}\"");
        !settings.contains(&row)
    };
    let methods = METHODS_THAT_CHANGE_AN_ENGINE.iter();
    let allowed: Vec<&&str> = methods.filter(is_allowed).collect();
    assert!(allowed.is_empty(), "{allowed:?}");
}

fn list_sources(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .flat_map(|path| {
            if path.is_dir() {
                list_sources(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

#[test]
fn only_one_file_sends_changes_to_an_engine() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mentions_a_change = |path: &PathBuf| {
        let source = fs::read_to_string(path).unwrap_or_default();
        source.contains("request_change") || source.contains("bollard::Docker")
    };
    let mut found: Vec<PathBuf> = list_sources(&sources)
        .into_iter()
        .filter(mentions_a_change)
        .map(|path| path.strip_prefix(&sources).unwrap().to_path_buf())
        .collect();
    found.sort();
    let sender = Path::new("exec").join("engine").join("connected.rs");
    let connection = Path::new("providers").join("docker").join("engine");
    assert!(found.contains(&sender));
    found.retain(|path| *path != sender && !path.starts_with(&connection));
    assert!(found.is_empty(), "{found:?}");
}
