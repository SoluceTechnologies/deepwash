use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use super::fixtures::{Downloads, explain_skip};
use super::samples::app_image;
use crate::model::Risk;

const FILE: &str = "Downloads/My Editor.AppImage";

fn is_left_alone(prepare: impl FnOnce(&mut Downloads, &Path)) -> bool {
    let mut downloads = Downloads::new();
    let path = downloads.write(FILE, &app_image());
    let before = downloads.find_only();
    downloads.ask_guard(&before).unwrap();
    prepare(&mut downloads, &path);
    let item = downloads.find_only();
    let Err(reason) = downloads.ask_guard(&before) else {
        return false;
    };
    assert!(explain_skip(&item).contains("launcher"), "{item:?}");
    assert!(reason.contains("launcher"), "{reason}");
    true
}

#[test]
fn an_integrated_appimage_is_left_alone() {
    for place in [
        ".local/share/applications/editor.desktop",
        ".local/share/applications/a/b/editor.desktop",
        ".config/autostart/editor.desktop",
        "Desktop/editor.desktop",
    ] {
        for command in [
            "Exec=\"{}\" %U",
            "Name=Editor\nTryExec = {}",
            "Exec=env A=1 \"{}\"",
        ] {
            let is_integrated = is_left_alone(|downloads, path| {
                let command = command.replace("{}", path.to_str().unwrap());
                downloads.write(place, command.as_bytes());
            });
            assert!(is_integrated, "{place} {command}");
        }
    }
}

#[test]
fn an_appimage_that_is_started_through_a_link_is_left_alone() {
    assert!(is_left_alone(|downloads, path| {
        fs::create_dir_all(downloads.locate(".local/bin")).unwrap();
        symlink(path, downloads.locate(".local/bin/editor")).unwrap();
    }));
    assert!(is_left_alone(|downloads, path| {
        fs::create_dir_all(downloads.locate("tools")).unwrap();
        symlink(path, downloads.locate("tools/editor")).unwrap();
        let launcher = ".local/share/applications/editor.desktop";
        downloads.write(launcher, b"Exec=\"$HOME/tools/editor\" %f");
    }));
}

#[test]
fn a_moved_data_folder_and_launchers_that_cannot_be_read_count() {
    assert!(is_left_alone(|downloads, _| {
        let launcher = "data/applications/editor.desktop";
        downloads.write(launcher, b"Exec=/x/my\\seditor.appimage");
        downloads.variables = vec![("XDG_DATA_HOME", downloads.locate("data").into())];
    }));
    assert!(is_left_alone(|downloads, _| {
        let long = vec![b'a'; 2 * 1024 * 1024];
        downloads.write(".local/share/applications/long.desktop", &long);
    }));
}

#[test]
fn other_launchers_change_nothing() {
    assert!(!is_left_alone(|downloads, _| {
        let folder = ".local/share/applications";
        let other = b"Name=My Editor.AppImage\nExec=/usr/bin/other %f\n";
        downloads.write(&format!("{folder}/other.desktop"), other);
        downloads.write(&format!("{folder}/note.txt"), b"Exec=My Editor.AppImage");
        let broken = downloads.locate(&format!("{folder}/broken.desktop"));
        symlink("gone", broken).unwrap();
    }));
}

#[test]
fn an_appimage_that_may_be_started_is_data() {
    let downloads = Downloads::new();
    let path = downloads.write(FILE, &app_image());
    let item = downloads.find_only();
    assert_eq!(item.risk, Risk::Costly);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    downloads.refuse(&item, "changed since it was shown");
    let item = downloads.find_only();
    assert_eq!(item.risk, Risk::Data);
    let reason = item.list_reasons_not_ticked().next().unwrap();
    assert!(reason.contains("the program that you use"), "{reason}");
}
