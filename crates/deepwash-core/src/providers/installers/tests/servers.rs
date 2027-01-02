use std::path::{Path, PathBuf};

use super::fixtures::Downloads;
#[cfg(unix)]
use super::fixtures::explain_skip;
#[cfg(unix)]
use super::samples::app_image;
use super::samples::disk_image;
use crate::model::Plan;
use crate::platform::questions::WatchedPlace;
use crate::safety::tests::fixtures::link_to_folder;

fn scan_without_asking(downloads: &mut Downloads, server: &Path) -> Plan {
    downloads.servers = vec![server.to_path_buf()];
    let watched = WatchedPlace::start(server);
    let plan = downloads.scan();
    watched.assert_never_asked();
    plan
}

fn list_paths(plan: &Plan) -> Vec<PathBuf> {
    let paths = plan.items.iter().filter_map(|item| item.find_path());
    paths.map(Path::to_path_buf).collect()
}

#[test]
fn a_download_folder_on_a_server_is_named_and_never_asked() {
    let mut downloads = Downloads::new();
    downloads.write("Downloads/a.dmg", &disk_image());
    let near = downloads.write("Desktop/b.dmg", &disk_image());
    let server = downloads.locate("Downloads");
    let plan = scan_without_asking(&mut downloads, &server);
    assert_eq!(list_paths(&plan), [near]);
    assert!(plan.notes[0].contains("on a network") && plan.is_incomplete);
}

#[test]
fn a_download_folder_that_a_link_puts_on_a_server_is_never_asked() {
    let mut downloads = Downloads::new();
    downloads.write("server/shared/a.dmg", &disk_image());
    let shared = downloads.locate("server/shared");
    link_to_folder(&shared, &downloads.locate("Downloads"));
    assert_eq!(list_paths(&downloads.scan()), [shared.join("a.dmg")]);
    let server = downloads.locate("server");
    let plan = scan_without_asking(&mut downloads, &server);
    assert!(plan.items.is_empty() && plan.is_incomplete, "{plan:?}");
}

#[test]
fn a_server_inside_or_beside_a_download_folder_is_never_asked() {
    for server in ["Downloads/server", "server"] {
        let mut downloads = Downloads::new();
        let near = downloads.write("Downloads/a.dmg", &disk_image());
        downloads.write(&format!("{server}/b.dmg"), &disk_image());
        let server = downloads.locate(server);
        let plan = scan_without_asking(&mut downloads, &server);
        assert_eq!(list_paths(&plan), [near]);
    }
}

#[test]
fn a_project_file_on_a_server_keeps_what_is_beside_it() {
    let mut downloads = Downloads::new();
    downloads.write("Downloads/work/a.dmg", &disk_image());
    let file = downloads.write("Downloads/work/Cargo.toml", b"");
    let plan = scan_without_asking(&mut downloads, &file);
    assert!(plan.items.is_empty(), "{plan:?}");
}

#[test]
fn the_guard_refuses_an_installer_that_is_on_a_server_now() {
    let mut downloads = Downloads::new();
    downloads.write("Downloads/a.dmg", &disk_image());
    let item = downloads.find_only();
    let server = downloads.locate("Downloads");
    downloads.servers = vec![server.clone()];
    let watched = WatchedPlace::start(&server);
    downloads.refuse(&item, "no longer an old installer");
    watched.assert_never_asked();
}

#[cfg(unix)]
#[test]
fn launchers_on_a_server_are_never_asked_and_leave_the_appimage_alone() {
    let mut downloads = Downloads::new();
    downloads.write("Downloads/tool.AppImage", &app_image());
    downloads.write(
        ".local/share/applications/other.desktop",
        b"Exec=/bin/other",
    );
    for server in [".local/share/applications", ".config/autostart"] {
        let server = downloads.locate(server);
        std::fs::create_dir_all(&server).unwrap();
        let plan = scan_without_asking(&mut downloads, &server);
        let reason = explain_skip(&plan.items[0]);
        assert!(reason.contains("on a network"), "{reason}");
    }
}

#[cfg(unix)]
#[test]
fn a_program_on_a_server_is_never_asked_and_hides_no_launcher_of_the_appimage() {
    use std::os::unix::fs::symlink;

    let mut downloads = Downloads::new();
    let file = downloads.write("Downloads/tool.AppImage", &app_image());
    let program = downloads.write("server/program", b"");
    let command = format!("Exec={}\n", program.display());
    let launcher = ".local/share/applications/program.desktop";
    downloads.write(launcher, command.as_bytes());
    std::fs::create_dir_all(downloads.locate("bin")).unwrap();
    symlink(&program, downloads.locate("bin/program")).unwrap();
    let server = downloads.locate("server");
    let plan = scan_without_asking(&mut downloads, &server);
    assert_eq!(plan.items[0].state, crate::model::State::Available);
    symlink(&file, downloads.locate("bin/tool")).unwrap();
    let plan = scan_without_asking(&mut downloads, &server);
    assert!(explain_skip(&plan.items[0]).contains("so it is a program that you use"));
}
