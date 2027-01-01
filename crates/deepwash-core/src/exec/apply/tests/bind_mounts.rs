use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::fixtures::{Applied, Workshop};
use crate::exec::removal::race::{Step, interfere};
use crate::model::{Item, Size};
use crate::safety::tests::browser_caches::CHROME;
use crate::safety::tests::fixtures::report_not_run;
use crate::safety::{Guard, Refusal};

const INSIDE_NAMESPACE: &str = "DEEPWASH_TEST_MAY_MOUNT";
const START_IN_NAMESPACE: [&str; 3] = ["--user", "--map-root-user", "--mount"];

fn may_mount(test_name: &str) -> bool {
    if env::var_os(INSIDE_NAMESPACE).is_some() {
        return true;
    }
    let start = |program: &Path, arguments: &[&str]| {
        Command::new("unshare")
            .args(START_IN_NAMESPACE)
            .arg(program)
            .args(arguments)
            .env(INSIDE_NAMESPACE, "1")
            .output()
    };
    let can_mount = start(Path::new("mount"), &["--bind", "/tmp", "/tmp"])
        .is_ok_and(|output| output.status.success());
    if !can_mount {
        report_not_run("this system does not let a user namespace mount a folder");
        return false;
    }
    let full_name = format!(
        "{}::{test_name}",
        module_path!().split_once("::").unwrap().1
    );
    let output = start(
        &env::current_exe().unwrap(),
        &["--exact", "--nocapture", &full_name],
    )
    .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    false
}

fn mount(source: &Path, place: &Path) {
    let status = Command::new("mount")
        .arg("--bind")
        .args([source, place])
        .status()
        .unwrap();
    assert!(status.success());
}

struct Scene {
    workshop: Workshop,
    target: PathBuf,
    precious: PathBuf,
}

impl Scene {
    fn new() -> Self {
        let mut workshop = Workshop::new();
        let target = workshop.add_project("app");
        for name in ["first", "second", "third"] {
            let file = format!("projects/app/target/{name}/file");
            workshop.home.create_file(&file);
        }
        let precious = workshop.home.create_file("precious/photo");
        workshop.home.create_file("precious/album/photo");
        Self {
            workshop,
            target,
            precious: precious.parent().unwrap().to_path_buf(),
        }
    }

    fn assert_precious_files_are_intact(&self, circumstance: &str) {
        for file in ["photo", "album/photo"] {
            assert!(self.precious.join(file).exists(), "{circumstance}: {file}");
        }
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        let inside = ["debug/app", "debug", "first", "second", "third"];
        let places = inside.map(|name| self.target.join(name));
        for place in places.iter().chain([&self.target]) {
            let _ = Command::new("umount").arg("-q").arg(place).output();
        }
    }
}

fn mount_on_every_subfolder(precious: &Path, target: &Path) {
    for name in ["debug", "first", "second", "third"] {
        let place = target.join(name);
        if place.exists() {
            mount(precious, &place);
        }
    }
}

fn apply_with_interference(
    workshop: &Workshop,
    wanted: Step,
    change: impl FnOnce() + 'static,
) -> Applied {
    let mut change = Some(change);
    let (applied, reached) = interfere(
        move |step| {
            if step == wanted
                && let Some(change) = change.take()
            {
                change();
            }
        },
        || workshop.apply_everything(),
    );
    assert!(reached.contains(&wanted));
    applied
}

#[test]
fn a_mount_that_appears_inside_during_the_removal_is_never_emptied() {
    if !may_mount("a_mount_that_appears_inside_during_the_removal_is_never_emptied") {
        return;
    }
    const MOUNTED: &str = "another filesystem is mounted there";
    const BUSY: &str = "cannot be removed";
    for (step, expected, freed) in [
        (Step::OpeningItem, MOUNTED, Size::Exact(0)),
        (Step::EnteringSubfolder, MOUNTED, Size::Exact(0)),
        (Step::LeavingSubfolder, BUSY, Size::AtLeast(0)),
    ] {
        let scene = Scene::new();
        let (precious, target) = (scene.precious.clone(), scene.target.clone());
        let applied = apply_with_interference(&scene.workshop, step, move || {
            mount_on_every_subfolder(&precious, &target);
        });
        scene.assert_precious_files_are_intact(&format!("{step:?}"));
        let reason = applied.explain_failure("app");
        assert!(reason.contains(expected), "{step:?}: {reason}");
        assert_eq!(applied.report.freed, freed, "{step:?}: {reason}");
    }
}

#[test]
fn a_mount_that_appears_over_the_item_is_never_emptied() {
    if !may_mount("a_mount_that_appears_over_the_item_is_never_emptied") {
        return;
    }
    let scene = Scene::new();
    let (precious, target) = (scene.precious.clone(), scene.target.clone());
    let applied = apply_with_interference(&scene.workshop, Step::OpeningItem, move || {
        mount(&precious, &target);
    });
    scene.assert_precious_files_are_intact("over the item");
    let reason = applied.explain_skip("app");
    assert!(reason.contains("another filesystem is mounted"), "{reason}");
}

#[test]
fn a_file_mounted_over_a_file_of_the_item_stays() {
    if !may_mount("a_file_mounted_over_a_file_of_the_item_stays") {
        return;
    }
    let scene = Scene::new();
    let (photo, file) = (scene.precious.join("photo"), scene.target.join("debug/app"));
    apply_with_interference(&scene.workshop, Step::OpeningItem, move || {
        mount(&photo, &file);
    });
    scene.assert_precious_files_are_intact("over a file");
}

struct MountingGuard {
    precious: PathBuf,
    target: PathBuf,
}

impl Guard for MountingGuard {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        mount_on_every_subfolder(&self.precious, &self.target);
        Ok(())
    }
}

#[test]
fn a_mount_that_appears_after_the_first_check_refuses_the_whole_item() {
    if !may_mount("a_mount_that_appears_after_the_first_check_refuses_the_whole_item") {
        return;
    }
    let mut scene = Scene::new();
    scene.workshop.reads_real_mounts = true;
    scene.workshop.guard_with(MountingGuard {
        precious: scene.precious.clone(),
        target: scene.target.clone(),
    });
    let applied = scene.workshop.apply_everything();
    scene.assert_precious_files_are_intact("after the first check");
    let reason = applied.explain_skip("app");
    assert!(reason.contains("another filesystem is mounted"), "{reason}");
    assert_eq!(fs::read_dir(&scene.target).unwrap().count(), 4);
}

#[test]
fn a_folder_that_is_a_profile_by_its_identity_is_refused() {
    if !may_mount("a_folder_that_is_a_profile_by_its_identity_is_refused") {
        return;
    }
    let scene = Scene::new();
    let home = &scene.workshop.home;
    let real_cache = home.create_folder(&format!("{CHROME}/Default/Cache"));
    home.create_folder(&format!("{CHROME}/Default/Local Storage"));
    let other_name = home.create_folder(&format!("{CHROME}/Profile 1/Cache"));
    let gate = home.open_gate();
    for place in [&scene.target, &other_name] {
        mount(&home.path(CHROME), place);
        for below in ["", "Default", "Default/Cache", "Default/Local Storage"] {
            let outcome = gate.check(&home.describe(&place.join(below)));
            let is_refused = matches!(outcome, Err(Refusal::Protected { .. }));
            assert!(is_refused, "{} {below}: {outcome:?}", place.display());
        }
        assert!(gate.check(&home.describe(&real_cache)).is_ok());
        let status = Command::new("umount").arg(place).status().unwrap();
        assert!(status.success());
    }
}
