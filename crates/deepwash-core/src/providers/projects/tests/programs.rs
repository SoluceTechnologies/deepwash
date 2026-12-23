use std::process::{Child, Command, Stdio};
use std::sync::mpsc;

use super::fixtures::{Workshop, merge};
use crate::model::CancelToken;

pub struct WaitingProgram(Child);

impl WaitingProgram {
    pub fn start_in(folder: &std::path::Path) -> Self {
        let mut command = if cfg!(windows) {
            Command::new("cmd")
        } else {
            Command::new("cat")
        };
        let child = command
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        Self(child)
    }
}

impl Drop for WaitingProgram {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn running_project_is_unticked() {
    let workshop = Workshop::new();
    for project in ["used", "idle", "used-by-nobody"] {
        workshop.write(&format!("{project}/Cargo.toml"));
        workshop.write(&format!("{project}/src/main.rs"));
        workshop.write(&format!("{project}/target/output"));
    }
    let _program = WaitingProgram::start_in(&workshop.path("used/src"));
    let found = workshop.scan();
    assert!(found.is_offered(&workshop, "used/target"));
    assert!(!found.is_ticked(&workshop, "used/target"));
    let reasons = found.list_reasons(&workshop, "used/target");
    assert!(reasons[0].contains("runs in this project"), "{reasons:?}");
    assert!(found.is_ticked(&workshop, "idle/target"));
    assert!(found.is_ticked(&workshop, "used-by-nobody/target"));
}

#[test]
fn a_program_anywhere_in_a_project_of_several_packages_unticks_them_all() {
    let workshop = Workshop::new();
    workshop.write("mono/package.json");
    workshop.write("mono/tools/script.js");
    workshop.write("mono/packages/app/package.json");
    workshop.write("mono/packages/app/.next/page.html");
    let _program = WaitingProgram::start_in(&workshop.path("mono/tools"));
    let found = workshop.scan();
    assert!(!found.is_ticked(&workshop, "mono/packages/app/.next"));
    assert!(
        workshop
            .ask_guard(found.get(&workshop, "mono/packages/app/.next"))
            .is_err()
    );
}

#[test]
fn nothing_is_ticked_when_running_programs_are_unknown() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    let projects = workshop.projects(&[workshop.path("")], &[]);
    let (sender, receiver) = mpsc::channel();
    projects
        .scan_knowing_programs(&|| None, &CancelToken::new(), &sender)
        .unwrap();
    drop(sender);
    let found = merge(receiver.iter());
    assert!(found.is_offered(&workshop, "app/target"));
    assert!(!found.is_ticked(&workshop, "app/target"));
    assert!(
        found.notes[0].contains("running programs"),
        "{:?}",
        found.notes
    );
}
