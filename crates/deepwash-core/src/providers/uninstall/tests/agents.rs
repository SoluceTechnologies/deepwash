use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::fixtures::{TestHome, list_one, make_bundle};
use crate::applications::Application;
use crate::providers::uninstall::{LeftoverKind, ShownAgent, Tie};
use crate::safety::System;
use crate::safety::tests::fixtures::{link_to_folder, report_not_run};

const AGENT: &str = "Library/LaunchAgents/draw.agent.plist";

struct AgentHome {
    home: TestHome,
    draw: Application,
}

impl AgentHome {
    fn new() -> Self {
        let home = TestHome::with(&[
            "Apps/Draw.app/Contents/MacOS/draw",
            "Apps/Draw.app2/draw",
            "Apps/Notes.app/Contents/MacOS/notes",
        ]);
        let draw = Self::make_application(&home, "Draw", "com.acme.draw");
        Self { home, draw }
    }

    fn make_application(home: &TestHome, name: &str, identifier: &str) -> Application {
        Application {
            place: Some(home.home.path(&format!("Apps/{name}.app"))),
            ..make_bundle(name, identifier)
        }
    }

    fn write_agent(&self, place: &str, label: &str, program: &str) {
        let program = self.home.home.path(program);
        let content = format!(
            "<plist version=\"1.0\"><dict><key>Label</key><string>{label}</string>\
             <key>ProgramArguments</key><array><string>{}</string><string>--quiet</string></array>\
             </dict></plist>",
            program.display()
        );
        let file = self.home.home.create_file(place);
        fs::write(file, content).unwrap();
    }

    fn list(&self, others: &[Application]) -> Vec<PathBuf> {
        let mut installed = list_one(&self.draw);
        installed.applications.extend_from_slice(others);
        let leftovers = self.home.find(System::MacOs, &self.draw, &installed);
        for found in &leftovers.found {
            assert_eq!((found.kind, found.tie), (LeftoverKind::Agent, Tie::Program));
        }
        leftovers.found.into_iter().map(|one| one.path).collect()
    }
}

#[test]
fn an_agent_whose_program_is_inside_the_bundle_is_found() {
    let agents = AgentHome::new();
    agents.write_agent(AGENT, "draw.agent", "Apps/Draw.app/Contents/MacOS/draw");
    assert_eq!(agents.list(&[]), [agents.home.home.path(AGENT)]);
}

#[test]
fn an_agent_keeps_its_label_and_its_program() {
    for (label, bears_the_identifier) in [
        ("com.acme.draw", true),
        ("com.Acme.draw.agent", true),
        ("com.acme.draw2", false),
        ("com.acme", false),
        ("own.script", false),
    ] {
        let agents = AgentHome::new();
        let program = "Apps/Draw.app/Contents/MacOS/draw";
        agents.write_agent(AGENT, label, program);
        let installed = list_one(&agents.draw);
        let leftovers = agents.home.find(System::MacOs, &agents.draw, &installed);
        let expected = ShownAgent {
            label: label.into(),
            program: agents.home.home.path(program),
            bears_the_identifier,
        };
        assert_eq!(leftovers.found[0].agent, Some(expected));
    }
}

#[test]
fn an_agent_outside_the_bundle_is_left_alone() {
    for program in [
        "Apps/Draw.app2/draw",
        "Apps/Notes.app/Contents/MacOS/notes",
        "Apps/Draw.app/../Notes.app/Contents/MacOS/notes",
        "Apps/Draw.app/Contents/MacOS/gone",
        "Apps/Draw.app",
    ] {
        let agents = AgentHome::new();
        agents.write_agent(AGENT, "com.acme.draw.agent", program);
        assert_eq!(agents.list(&[]), [] as [PathBuf; 0], "{program}");
    }
}

#[test]
fn an_agent_that_starts_something_else_through_a_link_is_left_alone() {
    let agents = AgentHome::new();
    let link = agents.home.home.path("Apps/Draw.app/Contents/MacOS/other");
    let notes = agents.home.home.path("Apps/Notes.app/Contents/MacOS/notes");
    link_to_folder(&notes, &link);
    agents.write_agent(AGENT, "draw.agent", "Apps/Draw.app/Contents/MacOS/other");
    assert_eq!(agents.list(&[]), [] as [PathBuf; 0]);
}

#[test]
fn an_agent_that_bears_the_name_of_another_application_stays() {
    let program = "Apps/Draw.app/Contents/MacOS/draw";
    for (place, label) in [
        (AGENT, "com.acme.notes"),
        (AGENT, "com.acme.Notes.agent"),
        ("Library/LaunchAgents/com.acme.notes.plist", "draw"),
    ] {
        let agents = AgentHome::new();
        agents.write_agent(place, label, program);
        let notes = AgentHome::make_application(&agents.home, "Notes", "com.acme.notes");
        assert_eq!(agents.list(&[notes]), [] as [PathBuf; 0], "{place}");
        assert_eq!(agents.list(&[]).len(), 1);
    }
}

#[test]
fn an_agent_of_a_copy_or_of_an_incomplete_list_stays() {
    let agents = AgentHome::new();
    agents.write_agent(AGENT, "draw.agent", "Apps/Draw.app/Contents/MacOS/draw");
    let copy = AgentHome::make_application(&agents.home, "Draw Beta", "com.acme.draw");
    assert_eq!(agents.list(&[copy]), [] as [PathBuf; 0]);
    let mut installed = list_one(&agents.draw);
    installed.readable_traces.clear();
    let found = agents
        .home
        .find(System::MacOs, &agents.draw, &installed)
        .found;
    assert_eq!(found, []);
}

#[test]
fn a_folder_of_agents_that_cannot_be_read_is_told() {
    let agents = AgentHome::new();
    agents.write_agent(AGENT, "draw.agent", "Apps/Draw.app/Contents/MacOS/draw");
    let folder = agents.home.home.path("Library/LaunchAgents");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o100)).unwrap();
    if fs::read_dir(&folder).is_ok() {
        return report_not_run("this account reads every folder");
    }
    let installed = list_one(&agents.draw);
    let leftovers = agents.home.find(System::MacOs, &agents.draw, &installed);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(leftovers.found, []);
    assert_eq!(leftovers.left_alone[0].path, folder);
}

#[test]
fn damaged_agents_are_ignored() {
    let agents = AgentHome::new();
    for (place, content) in [
        ("Library/LaunchAgents/a.plist", "nothing"),
        ("Library/LaunchAgents/b.plist", "bplist00"),
        ("Library/LaunchAgents/c.plist", "<plist><dict/></plist>"),
    ] {
        fs::write(agents.home.home.create_file(place), content).unwrap();
    }
    agents.write_agent(
        "Library/LaunchAgents/copy.txt",
        "draw",
        "Apps/Draw.app/Contents/MacOS/draw",
    );
    assert_eq!(agents.list(&[]), [] as [PathBuf; 0]);
}
