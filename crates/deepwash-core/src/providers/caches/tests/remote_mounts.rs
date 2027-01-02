use std::path::PathBuf;

use super::fixtures::{TOOL, Workshop, write_aged_file};
use crate::model::CancelToken;
use crate::platform::questions::WatchedPlace;
use crate::safety::tests::fixtures::{
    create_mount_table, create_mount_table_with_servers, link_to_folder,
};
use crate::sanitize::escape_text;

const IN_EVERY_FOLDER: &str = "paths.linux = ['~/.every/*/cached']";

fn assert_never_asked_when_scanned(workshop: &Workshop, servers: &[PathBuf]) -> Vec<String> {
    let watched: Vec<WatchedPlace> = servers
        .iter()
        .map(|place| WatchedPlace::start(place))
        .collect();
    let (result, plan) = workshop.try_to_scan(&CancelToken::new());
    result.unwrap();
    for place in watched {
        place.assert_never_asked();
    }
    for server in servers {
        let server = escape_text(server.as_os_str());
        let is_named = plan.notes.iter().any(|note| note.contains(&server));
        assert!(is_named, "{server}: {:?}", plan.notes);
    }
    assert!(plan.is_incomplete);
    workshop.list_places(&plan)
}

#[test]
fn a_cache_on_a_server_is_named_and_never_asked() {
    let mut workshop = Workshop::new(&[("tool", TOOL), ("every", IN_EVERY_FOLDER)]);
    workshop.write(".cache/tool/file");
    workshop.write(".every/near/cached/file");
    workshop.write(".every/far/cached/file");
    let servers = [".cache/tool", ".every/far"].map(|name| workshop.path(name));
    workshop.mounts = create_mount_table_with_servers(&servers);
    let found = assert_never_asked_when_scanned(&workshop, &servers);
    assert_eq!(found, [".every/near/cached"]);
}

#[test]
fn a_link_that_leads_to_a_server_is_not_followed() {
    let mut workshop = Workshop::new(&[("tool", TOOL)]);
    let server = workshop.outside("server");
    write_aged_file(&server.join("caches/tool/file"), 30);
    link_to_folder(&server.join("caches"), &workshop.path(".cache"));
    assert_eq!(workshop.list_found(), ["outside/server/caches/tool"]);

    workshop.mounts = create_mount_table_with_servers(std::slice::from_ref(&server));
    let found = assert_never_asked_when_scanned(&workshop, &[server]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn the_guard_refuses_a_cache_that_is_on_a_server_now() {
    let mut workshop = Workshop::new(&[("tool", TOOL)]);
    workshop.write(".cache/tool/file");
    let item = workshop.find_only();
    workshop.ask_guard(&item).unwrap();
    let server = workshop.path(".cache");
    workshop.mounts = create_mount_table_with_servers(std::slice::from_ref(&server));
    let watched = WatchedPlace::start(&server);
    workshop.refuse(&item, "may never answer");
    watched.assert_never_asked();
}

#[test]
fn a_link_to_the_version_in_use_on_a_server_keeps_every_version() {
    let versions = "paths.linux = ['~/.tool/versions/*']\n\
        versions = { current.linux = '~/.tool/current' }";
    let mut workshop = Workshop::new(&[("tool", versions)]);
    for version in ["1.0", "2.0", "3.0", "4.0"] {
        workshop.write(&format!(".tool/versions/{version}/file"));
    }
    let server = workshop.outside("server");
    write_aged_file(&server.join("tool/file"), 30);
    link_to_folder(&server.join("tool"), &workshop.path(".tool/current"));
    workshop.mounts = create_mount_table_with_servers(std::slice::from_ref(&server));
    let watched = WatchedPlace::start(&server);
    let plan = workshop.scan();
    watched.assert_never_asked();
    assert!(!plan.items.is_empty());
    for item in &plan.items {
        let reason = super::fixtures::explain_skip(item);
        assert!(reason.contains("may never answer"), "{reason}");
    }
}

#[test]
fn caches_on_another_disk_of_this_computer_are_still_found() {
    let mut workshop = Workshop::new(&[("tool", TOOL), ("every", IN_EVERY_FOLDER)]);
    workshop.write(".cache/tool/file");
    workshop.write(".every/disk/cached/file");
    let disks = [".cache", ".every/disk"].map(|name| workshop.path(name));
    workshop.mounts = create_mount_table(&disks);
    assert_eq!(workshop.list_found(), [".cache/tool", ".every/disk/cached"]);
}
