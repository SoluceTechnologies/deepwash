use std::fs;
#[cfg(unix)]
use std::path::Path;

use super::fixtures::Downloads;
use super::samples::{debian, disk_image};
#[cfg(unix)]
use crate::safety::tests::fixtures::report_not_run;

#[test]
fn only_downloads_and_desktop_are_searched_two_levels_deep() {
    let downloads = Downloads::new();
    for place in [
        "Downloads/a.dmg",
        "Downloads/old/b.dmg",
        "Downloads/old/deep/c.dmg",
        "Downloads/.hidden/d.dmg",
        "Desktop/e.dmg",
        "Documents/f.dmg",
        "g.dmg",
    ] {
        downloads.write(place, &disk_image());
    }
    downloads.write("Downloads/letter.dmg", b"a letter");
    let expected = ["Desktop/e.dmg", "Downloads/a.dmg", "Downloads/old/b.dmg"];
    assert_eq!(downloads.list_found(), expected);
}

#[test]
fn what_lies_in_a_project_or_a_repository_is_never_listed() {
    for mark in [
        "package.json",
        "go.mod",
        ".git/HEAD",
        ".hg/store",
        ".svn/wc.db",
    ] {
        let downloads = Downloads::new();
        downloads.write("Downloads/a.dmg", &disk_image());
        downloads.write("Downloads/app/b.deb", &debian());
        downloads.write(&format!("Downloads/app/{mark}"), b"{}");
        assert_eq!(downloads.list_found(), ["Downloads/a.dmg"], "{mark}");
        if !mark.starts_with('.') {
            continue;
        }
        downloads.write(&format!("Downloads/{mark}"), b"{}");
        let plan = downloads.scan();
        assert!(plan.items.is_empty() && plan.is_incomplete, "{mark}");
        assert!(
            plan.notes[0].contains("is not searched"),
            "{:?}",
            plan.notes
        );
    }
}

#[test]
fn a_project_file_that_was_downloaded_hides_no_installer() {
    let downloads = Downloads::new();
    downloads.write("Downloads/a.dmg", &disk_image());
    downloads.write("Downloads/package.json", b"{}");
    assert_eq!(downloads.list_found(), ["Downloads/a.dmg"]);
}

#[test]
fn a_folder_inside_a_project_is_not_searched_and_the_home_is_no_project() {
    let mut downloads = Downloads::new();
    downloads.write("work/app/files/a.dmg", &disk_image());
    downloads.write(".git/HEAD", b"settings of a person");
    downloads.folders = vec![downloads.locate("work/app/files")];
    assert_eq!(downloads.list_found(), ["work/app/files/a.dmg"]);
    downloads.write("work/Cargo.toml", b"");
    let plan = downloads.scan();
    assert!(plan.items.is_empty() && plan.is_incomplete);
    assert!(plan.notes[0].contains("holds the file of a project"));
}

#[test]
fn the_home_itself_is_left_out_with_a_note() {
    let mut downloads = Downloads::new();
    downloads.write("a.dmg", &disk_image());
    downloads.write(".hidden/b.dmg", &disk_image());
    fs::create_dir_all(downloads.home.join("Desktop")).unwrap();
    let above = downloads.home.parent().unwrap().to_path_buf();
    for (folder, expected) in [
        (downloads.home.clone(), "your home folder"),
        (
            downloads.home.join("Desktop").join(".."),
            "your home folder",
        ),
        (above, "your home folder"),
        (downloads.locate(".hidden"), "hidden folder"),
    ] {
        downloads.folders = vec![folder];
        let plan = downloads.scan();
        assert!(plan.items.is_empty() && plan.is_incomplete, "{plan:?}");
        assert!(plan.notes[0].contains(expected), "{:?}", plan.notes);
    }
}

#[test]
fn folders_that_overlap_list_each_file_once_and_a_missing_one_says_nothing() {
    let mut downloads = Downloads::new();
    downloads.write("Downloads/Desktop/a.dmg", &disk_image());
    downloads.folders = ["Downloads", "Downloads/Desktop", "missing"]
        .map(|place| downloads.locate(place))
        .into();
    let plan = downloads.scan();
    assert_eq!(plan.items.len(), 1);
    assert!(plan.notes.is_empty() && !plan.is_incomplete, "{plan:?}");
}

#[test]
fn a_mounted_folder_is_named_and_not_searched() {
    let mut downloads = Downloads::new();
    downloads.write("Downloads/disk/a.dmg", &disk_image());
    downloads.write("Downloads/b.dmg", &disk_image());
    downloads.mounts = vec![downloads.locate("Downloads/disk")];
    assert_eq!(downloads.list_found(), ["Downloads/b.dmg"]);
    let plan = downloads.scan();
    assert!(plan.notes[0].contains("mounted folder") && plan.is_incomplete);
}

#[cfg(unix)]
#[test]
fn a_link_is_never_an_installer_and_never_followed() {
    use std::os::unix::fs::symlink;

    let downloads = Downloads::new();
    let real = downloads.write("Documents/a.dmg", &disk_image());
    fs::create_dir_all(downloads.locate("Downloads")).unwrap();
    symlink(&real, downloads.locate("Downloads/a.dmg")).unwrap();
    symlink(real.parent().unwrap(), downloads.locate("Downloads/more")).unwrap();
    assert!(downloads.list_found().is_empty());
}

#[cfg(unix)]
#[test]
fn what_cannot_be_read_makes_the_list_incomplete() {
    use std::os::unix::fs::PermissionsExt;

    let downloads = Downloads::new();
    let set_mode = |path: &Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    let file = downloads.write("Downloads/a.dmg", &disk_image());
    downloads.write("Downloads/closed/b.dmg", &disk_image());
    let folder = downloads.locate("Downloads/closed");
    set_mode(&file, 0);
    set_mode(&folder, 0);
    let can_read_anyway = fs::read(&file).is_ok();
    let plan = downloads.scan();
    set_mode(&file, 0o600);
    set_mode(&folder, 0o700);
    if can_read_anyway {
        return report_not_run("this account reads everything");
    }
    assert!(plan.items.is_empty() && plan.is_incomplete, "{plan:?}");
    assert_eq!(plan.notes.len(), 2, "{:?}", plan.notes);
}
