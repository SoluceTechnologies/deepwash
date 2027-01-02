use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::fixtures::{Found, Workshop, collect};
use super::records::{NPM, PNPM};
use super::workspaces::{PACKAGES, write_npm_workspace, write_pnpm_workspace};
use crate::platform::questions::WatchedPlace;
use crate::platform::{Mount, Mounts};
use crate::providers::projects::Projects;
use crate::safety::tests::fixtures::{create_mount_table_with_servers, link_to_folder};
use crate::scan::Walker;

fn move_away(workshop: &Workshop, place: &str) -> PathBuf {
    let server = workshop.path_in_home("server/moved");
    fs::create_dir_all(server.parent().unwrap()).unwrap();
    fs::rename(workshop.path(place), &server).unwrap();
    server
}

fn move_behind_a_link(workshop: &Workshop, place: &str) -> PathBuf {
    let server = move_away(workshop, place);
    link_to_folder(&server, &workshop.path(place));
    server
}

fn scan_behind_a_server(workshop: &Workshop, server: &Path) -> Found {
    let watched = WatchedPlace::start(server);
    let mounts = create_mount_table_with_servers(&[server.to_path_buf()]);
    let projects = Projects {
        walker: Arc::new(Walker::new(Some(4), mounts).unwrap()),
        ..workshop.projects(&[workshop.path("")], &[])
    };
    let found = collect(&projects);
    watched.assert_never_asked();
    found
}

#[test]
fn install_records_behind_a_link_to_a_server_are_never_asked() {
    for (write_workspace, record, moved) in [
        (
            write_npm_workspace as fn(&Workshop, &str),
            NPM,
            "mono/node_modules",
        ),
        (write_pnpm_workspace, PNPM, "mono/node_modules"),
        (write_pnpm_workspace, PNPM, "mono/node_modules/.pnpm"),
    ] {
        let workshop = Workshop::new();
        write_workspace(&workshop, record);
        let server = move_behind_a_link(&workshop, moved);
        let found = scan_behind_a_server(&workshop, &server);
        assert!(!found.is_ticked(&workshop, PACKAGES), "{moved}");
    }
}

#[test]
fn install_records_behind_a_link_to_a_local_disk_still_cover_the_members() {
    let workshop = Workshop::new();
    write_npm_workspace(&workshop, NPM);
    let disk = move_behind_a_link(&workshop, "mono/node_modules");
    let server = workshop.path_in_home("another-server");
    let mounts = vec![
        Mount::on_a_local_disk("/"),
        Mount::on_a_server(server),
        Mount::on_a_local_disk(disk),
    ];
    let mounts = Arc::new(Mounts::from_entries(mounts).unwrap());
    let projects = Projects {
        walker: Arc::new(Walker::new(Some(4), mounts).unwrap()),
        ..workshop.projects(&[workshop.path("")], &[])
    };
    assert!(collect(&projects).is_ticked(&workshop, PACKAGES));
}

#[test]
fn a_mark_behind_a_link_to_a_server_is_never_asked() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    workshop.write("app/CVS/Entries");
    let server = move_behind_a_link(&workshop, "app/CVS");
    let found = scan_behind_a_server(&workshop, &server);
    assert!(!found.is_ticked(&workshop, "app/target"));
}

#[test]
fn a_history_that_a_link_or_a_line_puts_on_a_server_is_never_asked() {
    for leaves_a_line in [false, true] {
        let workshop = Workshop::new();
        workshop.write("app/Cargo.toml");
        workshop.write("app/target/output");
        workshop.start_repository("app", "target/\n");
        let server = move_away(&workshop, "app/.git");
        if leaves_a_line {
            workshop.write_text("app/.git", "gitdir: ../../server/moved\n");
        } else {
            link_to_folder(&server, &workshop.path("app/.git"));
        }
        assert!(workshop.scan().is_ticked(&workshop, "app/target"));
        let found = scan_behind_a_server(&workshop, &server);
        let reasons = found.list_reasons(&workshop, "app/target");
        assert!(reasons[0].contains("may never answer"), "{reasons:?}");
    }
}
