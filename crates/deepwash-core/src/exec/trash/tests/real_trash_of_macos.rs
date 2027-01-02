use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::real_trash::{RealTrash, take_back};
use crate::exec::analyzed_fixtures::{choose, send};
use crate::exec::apply_fixtures::Workshop;
use crate::exec::removal::race::{Step, interfere};
use crate::exec::trash::TrashError;
use crate::journal::Outcome;
use crate::model::Method;
use crate::platform::metadata;
use crate::safety::tests::fixtures::with_method;

#[test]
fn a_link_goes_as_a_link_and_its_target_stays() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let file = real.create_file();
    let link = file.with_extension("link");
    symlink(&file, &link).unwrap();
    let place = real.take(&link).unwrap();
    assert!(fs::symlink_metadata(&place).unwrap().is_symlink());
    assert!(file.exists());
    fs::remove_file(place).unwrap();
}

#[test]
fn a_file_swapped_at_the_last_moment_is_named_and_can_be_taken_back() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let file = real.create_file();
    let cleared = real.clear(&file);
    let letter = real.create_file();
    fs::write(&letter, "the only copy").unwrap();
    let file_too = file.clone();
    let change = move |step| {
        if step == Step::MovingToTrash {
            fs::rename(&letter, &file_too).unwrap();
        }
    };
    let (outcome, _) = interfere(change, || real.trash.take(&cleared));
    let error = outcome.unwrap_err();
    assert!(matches!(error, TrashError::Unclear { .. }), "{error}");
    let trashed = real.trash.find_place().unwrap();
    let trashed = trashed.join(file.file_name().unwrap());
    assert_eq!(fs::read_to_string(&trashed).unwrap(), "the only copy");
    take_back(&trashed);
}

struct AttachedDisk(PathBuf);

impl AttachedDisk {
    fn attach(image: &Path, place: &Path) -> Self {
        let run = |arguments: &[&str], file: &Path| {
            let output = Command::new("hdiutil").args(arguments).arg(file).output();
            let output = output.unwrap();
            assert!(output.status.success(), "{output:?}");
        };
        let create = ["create", "-size", "20m", "-fs", "APFS", "-volname", "test"];
        run(&create, image);
        let place = place.to_str().unwrap();
        run(&["attach", "-nobrowse", "-mountpoint", place], image);
        Self(place.into())
    }
}

impl Drop for AttachedDisk {
    fn drop(&mut self) {
        let detached = Command::new("hdiutil")
            .args(["detach", "-force"])
            .arg(&self.0)
            .output();
        assert!(detached.is_ok_and(|output| output.status.success()));
    }
}

#[test]
fn another_filesystem_is_refused_and_the_file_stays() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let place = real.home.create_folder("disk");
    let image = real.home.path("image.dmg");
    let disk = AttachedDisk::attach(&image, &place);
    let file = real.home.create_file("disk/setup.pkg");
    let identity = metadata(&file).unwrap().identity;
    let error = real.take(&file).unwrap_err();
    assert!(
        matches!(error, TrashError::OtherFilesystem { .. }),
        "{error}"
    );
    let forecast = real.trash.explain_why_it_stays(&file, &identity);
    assert_eq!(forecast, Some(error.to_string()));
    assert_eq!(fs::read_to_string(&file).unwrap(), "content");
    drop(disk);
}

#[test]
fn a_whole_run_moves_an_item_to_the_real_trash_and_says_where() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let mut workshop = Workshop::new();
    workshop.trash = real.trash.clone();
    let name = real.create_file();
    let name = name.file_name().unwrap().to_str().unwrap();
    let file = workshop.home.create_file(&format!("Downloads/{name}"));
    workshop.add_folder("installer", &file);
    let item = workshop.plan.items.remove(0);
    workshop.add_item(with_method(item, Method::Trash));
    let applied = workshop.apply_everything();
    assert_eq!(*applied.outcome("installer"), Outcome::Trashed);
    assert!(!file.exists());
    assert_eq!(applied.report.freed.known_bytes(), 0);
    let trash = applied.report.in_trash_at.unwrap();
    assert_eq!(Some(trash.as_path()), real.trash.find_place());
    let waiting = trash.join(name);
    assert_eq!(fs::read_to_string(&waiting).unwrap(), "content");
    take_back(&waiting);
}

#[test]
fn a_folder_marked_in_the_explorer_goes_to_the_real_trash_whole() {
    let Some(real) = RealTrash::open() else {
        return;
    };
    let mut workshop = Workshop::new();
    workshop.trash = real.trash.clone();
    let name = real.create_file();
    let name = name.file_name().unwrap().to_str().unwrap();
    let place = format!("videos/{name}");
    let film = workshop.home.create_file(&format!("{place}/deep/a.mkv"));
    choose(&mut workshop, &[&place]);
    let applied = send(&workshop);
    assert_eq!(*applied.outcome(&place), Outcome::Trashed);
    assert!(!film.exists());
    let waiting = real.trash.find_place().unwrap().join(name);
    let found = fs::read_to_string(waiting.join("deep/a.mkv")).unwrap();
    assert_eq!(found, "content");
    take_back(&waiting);
}
