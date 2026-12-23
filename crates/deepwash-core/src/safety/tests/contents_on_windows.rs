use std::ffi::OsStr;
use std::fs;
use std::mem;
use std::path::PathBuf;
use std::process::Command;

use super::contents::check_and_inspect;
use super::fixtures::{TemporaryHome, report_not_run};
use crate::safety::Refusal;

#[test]
fn contents_of_a_folder_whose_name_ends_with_a_dot_are_inspected() {
    let home = TemporaryHome::new();
    home.create_file("projects/app/target/name/harmless");
    let folder = home.path("projects/app/target");
    let literal = fs::canonicalize(&folder).unwrap();
    fs::create_dir(literal.join("name.")).unwrap();
    fs::create_dir(literal.join("name.").join(".ssh")).unwrap();
    assert!(matches!(
        check_and_inspect(&home, &folder),
        Err(Refusal::Protected { .. })
    ));
    fs::remove_dir(literal.join("name.").join(".ssh")).unwrap();
    fs::remove_dir(literal.join("name.")).unwrap();
}

struct MountedVolume {
    home: Option<TemporaryHome>,
    place: PathBuf,
}

impl MountedVolume {
    fn has_left_an_empty_folder(&self) -> bool {
        let is_folder = fs::symlink_metadata(&self.place).is_ok_and(|place| place.is_dir());
        is_folder && fs::read_dir(&self.place).is_ok_and(|mut entries| entries.next().is_none())
    }
}

impl Drop for MountedVolume {
    fn drop(&mut self) {
        let _ = run_mountvol(&[self.place.as_os_str(), OsStr::new("/D")]);
        let home = self.home.take();
        if !self.has_left_an_empty_folder() {
            eprintln!(
                "still mounted, so nothing was cleaned: {}",
                self.place.display()
            );
            mem::forget(home);
        }
    }
}

#[test]
fn a_volume_mounted_inside_refuses_the_item_even_when_no_table_lists_it() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let place = fs::canonicalize(home.create_folder("projects/app/target/disk")).unwrap();
    let place = PathBuf::from(place.to_str().unwrap().trim_start_matches(r"\\?\"));
    let drive: PathBuf = place.components().take(2).collect();
    let volume = run_mountvol(&[drive.as_os_str(), OsStr::new("/L")]).unwrap();
    let mounted = MountedVolume {
        home: Some(home),
        place,
    };
    if run_mountvol(&[mounted.place.as_os_str(), OsStr::new(volume.trim())]).is_none() {
        report_not_run("this account cannot mount a volume");
        return;
    }
    let refusal = check_and_inspect(mounted.home.as_ref().unwrap(), &folder).unwrap_err();
    assert!(
        matches!(&refusal, Refusal::MountInside { mount, .. } if mount.ends_with("disk")),
        "{refusal}"
    );
}

fn run_mountvol(arguments: &[&OsStr]) -> Option<String> {
    let output = Command::new("mountvol").args(arguments).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    output.status.success().then_some(text)
}
