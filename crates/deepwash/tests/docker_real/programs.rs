use std::fs;
use std::time::Duration;

use assert_cmd::Command;
use tempfile::TempDir;

use super::images::{Program, archive_files};

#[test]
fn the_files_of_a_made_up_image_can_be_read_and_run_on_this_system() {
    let folder = TempDir::new().unwrap();
    let archive = folder.path().join("archive.tar");
    let run = |program: Program, limit: Duration| {
        fs::write(&archive, archive_files(program, "made up")).unwrap();
        let mut extraction = Command::new("tar");
        extraction
            .arg("-xf")
            .arg(&archive)
            .arg("-C")
            .arg(folder.path());
        extraction.assert().success().stderr("");
        let content = fs::read_to_string(folder.path().join("content")).unwrap();
        assert_eq!(content, "made up");
        let mut command = Command::new(folder.path().join("program"));
        command.timeout(limit).output().unwrap().status.code()
    };
    if !cfg!(target_arch = "x86_64") {
        println!("NOT RUN: the made-up programs are for x86_64");
        return;
    }
    let ended = run(Program::EndsAtOnce, Duration::from_secs(20));
    assert_eq!(ended, Some(0));
    let still_there = run(Program::WaitsForever, Duration::from_millis(300));
    assert_eq!(still_there, None);
}
