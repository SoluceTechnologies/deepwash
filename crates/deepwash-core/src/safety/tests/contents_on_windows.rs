use std::fs;
use std::path::Component;
use std::process::Command;

use super::contents::check_and_inspect;
use super::fixtures::TemporaryHome;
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

#[test]
fn a_volume_mounted_inside_refuses_the_item_even_when_no_table_lists_it() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let Some(Component::Prefix(drive)) = folder.components().next() else {
        panic!("{} names no drive", folder.display());
    };
    let drive = drive.as_os_str().to_str().unwrap();
    let volume = run_command(&["mountvol", &format!(r"{drive}\"), "/L"]);
    let link = home
        .path("projects")
        .join("app")
        .join("target")
        .join("disk");
    run_command(&["mklink", "/J", link.to_str().unwrap(), volume.trim()]);
    let refusal = check_and_inspect(&home, &folder).unwrap_err();
    fs::remove_dir(&link).unwrap();
    assert!(
        matches!(&refusal, Refusal::MountInside { mount, .. } if mount.ends_with("disk")),
        "{refusal}"
    );
}

fn run_command(words: &[&str]) -> String {
    let output = Command::new("cmd").arg("/c").args(words).output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(output.status.success(), "{words:?}: {text}");
    text
}
