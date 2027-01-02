use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use super::fixtures::View;
use crate::applications::{Application, Identifier, Installed, Source, TraceKind};
use crate::exec::apply_fixtures::{Applied, Workshop};
use crate::exec::owner_fixtures::MadeUpSystem;
use crate::model::{Item, Plan, Selection, State, Tool};
use crate::safety::System;

pub const PROGRAM: &str = "Applications/Draw.app/Contents/MacOS/draw";
pub const HELPER: &str = "Applications/Draw.app/Contents/MacOS/helper";
pub const DRAW: &str = "Applications/Draw.app";
pub const CACHE: &str = "Library/Caches/com.acme.draw";
pub const SETTINGS: &str = "Library/Preferences/com.acme.draw.plist";
pub const DATA: &str = "Library/Application Support/com.acme.draw";
pub const AGENT: &str = "Library/LaunchAgents/com.acme.draw.agent.plist";

pub struct Bundles {
    pub workshop: Workshop,
    pub system: MadeUpSystem,
    pub installed: Installed,
}

impl Bundles {
    pub fn new() -> Self {
        let mut workshop = Workshop::new();
        let outer = workshop.home.outer_folder().to_path_buf();
        workshop.sandbox = Some(outer.clone());
        workshop.home.create_file(PROGRAM);
        workshop.home.create_file(HELPER);
        let information = "Applications/Draw.app/Contents/Info.plist";
        let information = workshop.home.create_file(information);
        let content = "<plist version=\"1.0\"><dict><key>CFBundleExecutable</key>\
            <string>draw</string></dict></plist>";
        fs::write(information, content).unwrap();
        let system = MadeUpSystem::at(&outer.join("system"), &workshop.home.dirs.home);
        system.add_user_program("launchctl", "echo \"$*\" >> order");
        workshop.owner_tools = system.tools();
        let mut bundles = Self {
            workshop,
            system,
            installed: Installed::default(),
        };
        bundles.add("Draw", "com.acme.draw");
        bundles
    }

    pub fn add(&mut self, name: &str, identifier: &str) -> &mut Application {
        let place = self.workshop.home.path(&format!("Applications/{name}.app"));
        self.installed.applications.push(Application {
            version: Some("1.0".into()),
            identifiers: vec![Identifier::BundleId(identifier.into())],
            place: Some(place),
            ..Application::new(Source::Bundle, name.into())
        });
        self.installed.applications.last_mut().unwrap()
    }

    pub fn write_agent(&self, file: &str, label: &str, program: &str) {
        let program = self.workshop.home.path(program);
        let content = format!(
            "<plist version=\"1.0\"><dict><key>Label</key><string>{label}</string>\
             <key>Program</key><string>{}</string></dict></plist>",
            program.display()
        );
        fs::write(self.workshop.home.create_file(file), content).unwrap();
    }

    pub fn view(&self) -> View {
        let installed = Installed {
            readable_traces: [TraceKind::BundleIdentifier].into(),
            ..self.installed.clone()
        };
        View {
            made_up_offers: Vec::new(),
            system: System::MacOs,
            known: Some(installed),
            root: self.system.root.clone(),
            dirs: self.workshop.home.dirs.clone(),
            source: Source::Bundle,
            keep: self.workshop.keep.clone(),
            tools: self.workshop.owner_tools.clone(),
            programs_are_known: true,
        }
    }

    pub fn scan(&self) -> Plan {
        self.view().scan()
    }

    pub fn find(&self, label: &str) -> Item {
        let mut items = self.scan().items.into_iter();
        items.find(|item| item.label == label).unwrap()
    }

    pub fn explain(&self, label: &str) -> String {
        match self.find(label).state {
            State::Available => String::new(),
            State::Skipped(reason) | State::Protected(reason) => reason.text,
        }
    }

    pub fn apply(&mut self, change: impl FnOnce(&mut Self)) -> Applied {
        let draw = self.identify();
        self.apply_all_of(&[draw], change)
    }

    pub fn apply_all_of(&mut self, ids: &[String], change: impl FnOnce(&mut Self)) -> Applied {
        self.workshop.plan = self.scan();
        change(self);
        let mut selection = Selection::default();
        selection
            .apply_flags(&self.workshop.plan, ids, &[])
            .unwrap();
        self.workshop.guard_tool_with(Tool::Uninstall, self.view());
        self.workshop.apply_selection(&selection, None, |_| {})
    }

    pub fn identify(&self) -> String {
        let draw = self.workshop.home.path(DRAW);
        format!("application:bundle:com.acme.draw@{}", draw.display())
    }

    pub fn plant_leftovers(&self) -> [String; 4] {
        self.write_agent(AGENT, "com.acme.draw.agent", HELPER);
        [CACHE, SETTINGS, DATA, AGENT].map(|place| {
            let home = &self.workshop.home;
            match place {
                AGENT => home.path(place),
                SETTINGS => home.create_file(place),
                _ => home
                    .create_file(&format!("{place}/file"))
                    .parent()
                    .unwrap()
                    .into(),
            }
            .display()
            .to_string()
        })
    }

    pub fn find_by_id(&self, id: &str) -> Item {
        let mut items = self.scan().items.into_iter();
        items.find(|item| item.id == id).unwrap()
    }

    pub fn in_the_trash(&self) -> PathBuf {
        self.workshop.home.path(".local/share/Trash/files/Draw.app")
    }
}

pub struct Started(Child);

impl Started {
    pub fn run(bundles: &Bundles, place: &str) -> Self {
        let program = bundles.workshop.home.path(place);
        let _ = fs::remove_file(&program);
        let mut copy = Command::new("/bin/cp");
        assert!(
            copy.arg("/bin/sh")
                .arg(&program)
                .status()
                .unwrap()
                .success()
        );
        let mut started = Command::new(&program);
        let started = started.args(["-c", "read -r line"]);
        Self(
            started
                .stdin(Stdio::piped())
                .current_dir("/")
                .spawn()
                .unwrap(),
        )
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn find_detail<'a>(item: &'a Item, name: &str) -> &'a str {
    let mut details = item.details.iter();
    details
        .find(|(key, _)| key == name)
        .map_or("", |one| &one.1)
}
