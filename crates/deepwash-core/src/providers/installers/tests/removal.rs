use std::fs;

use super::fixtures::Downloads;
use super::samples::{app_image, disk_image};
use crate::exec::Trash;
use crate::exec::apply_fixtures::Workshop;
use crate::journal::Outcome;
use crate::model::{Item, Tool};
use crate::safety::Guard;

struct AskedLater(Downloads);

impl Guard for AskedLater {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        self.0.ask_guard(item)
    }
}

fn prepare(is_permanent: bool, name: &str, content: &[u8]) -> (Workshop, Item) {
    let mut workshop = Workshop::new();
    let mut downloads = Downloads::at(&workshop.home.dirs.home);
    downloads.is_permanent = is_permanent;
    downloads.write(name, content);
    let item = downloads.find_only();
    workshop.add_item(item.clone());
    workshop.guard_tool_with(Tool::Installer, AskedLater(downloads));
    (workshop, item)
}

#[test]
fn installer_apply_moves_to_the_trash() {
    let (workshop, item) = prepare(false, "Downloads/a.dmg", &disk_image());
    let applied = workshop.apply_everything();
    assert_eq!(*applied.outcome(&item.id), Outcome::Trashed);
    let waiting = workshop.home.path(".local/share/Trash/files/a.dmg");
    assert_eq!(fs::read(waiting).unwrap(), disk_image());
    assert!(!item.find_path().unwrap().exists());
}

#[test]
fn permanent_removes() {
    let (workshop, item) = prepare(true, "Downloads/a.dmg", &disk_image());
    let applied = workshop.apply_everything();
    assert_eq!(*applied.outcome(&item.id), Outcome::Removed);
    assert!(!item.find_path().unwrap().exists());
    assert!(!workshop.home.path(".local/share/Trash").exists());
}

#[test]
fn an_appimage_integrated_after_the_scan_stays() {
    for is_permanent in [false, true] {
        let name = "Downloads/Editor.AppImage";
        let (workshop, item) = prepare(is_permanent, name, &app_image());
        let launcher = ".local/share/applications/editor.desktop";
        Downloads::at(&workshop.home.dirs.home).write(launcher, b"Exec=Editor.AppImage");
        let applied = workshop.apply_everything();
        assert!(applied.explain_skip(&item.id).contains("launcher"));
        assert!(item.find_path().unwrap().exists());
    }
}

#[test]
fn a_closed_trash_removes_nothing() {
    let (mut workshop, item) = prepare(false, "Downloads/a.dmg", &disk_image());
    workshop.trash = Trash::closed();
    let applied = workshop.apply_everything();
    assert!(applied.explain_skip(&item.id).contains("no Trash"));
    assert!(item.find_path().unwrap().exists());
}
