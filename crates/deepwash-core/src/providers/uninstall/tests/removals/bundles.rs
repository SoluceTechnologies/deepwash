use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::fixtures::View;
use crate::applications::{Application, Identifier, Installed, Locked, Source, TraceKind};
use crate::exec::apply_fixtures::{Applied, Workshop};
use crate::exec::owner_fixtures::MadeUpSystem;
use crate::journal::Outcome;
use crate::model::{Item, Method, Plan, Risk, Selection, Size, State, Target, Tool};
use crate::safety::{Guard, System};

const PROGRAM: &str = "Applications/Draw.app/Contents/MacOS/draw";
const DRAW: &str = "Applications/Draw.app";
const AGENT: &str = "Library/LaunchAgents/com.acme.draw.agent.plist";

struct Bundles {
    workshop: Workshop,
    system: MadeUpSystem,
    installed: Installed,
}

impl Bundles {
    fn new() -> Self {
        let mut workshop = Workshop::new();
        let outer = workshop.home.outer_folder().to_path_buf();
        workshop.sandbox = Some(outer.clone());
        workshop.home.create_file(PROGRAM);
        workshop
            .home
            .create_file("Applications/Draw.app/Contents/Info.plist");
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

    fn add(&mut self, name: &str, identifier: &str) -> &mut Application {
        let place = self.workshop.home.path(&format!("Applications/{name}.app"));
        self.installed.applications.push(Application {
            version: Some("1.0".into()),
            identifiers: vec![Identifier::BundleId(identifier.into())],
            place: Some(place),
            ..Application::new(Source::Bundle, name.into())
        });
        self.installed.applications.last_mut().unwrap()
    }

    fn write_agent(&self, file: &str, label: &str, program: &str) {
        let program = self.workshop.home.path(program);
        let content = format!(
            "<plist version=\"1.0\"><dict><key>Label</key><string>{label}</string>\
             <key>Program</key><string>{}</string></dict></plist>",
            program.display()
        );
        fs::write(self.workshop.home.create_file(file), content).unwrap();
    }

    fn view(&self) -> View {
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

    fn scan(&self) -> Plan {
        self.view().scan()
    }

    fn find(&self, label: &str) -> Item {
        let mut items = self.scan().items.into_iter();
        items.find(|item| item.label == label).unwrap()
    }

    fn explain(&self, label: &str) -> String {
        match self.find(label).state {
            State::Available => String::new(),
            State::Skipped(reason) | State::Protected(reason) => reason,
        }
    }

    fn apply(&mut self, change: impl FnOnce(&mut Self)) -> Applied {
        self.workshop.plan = self.scan();
        change(self);
        let mut selection = Selection::default();
        let id = self.identify();
        selection
            .apply_flags(&self.workshop.plan, &[id], &[])
            .unwrap();
        self.workshop.guard_tool_with(Tool::Uninstall, self.view());
        self.workshop.apply_selection(&selection, None, |_| {})
    }

    fn identify(&self) -> String {
        let draw = self.workshop.home.path(DRAW);
        format!("application:bundle:com.acme.draw@{}", draw.display())
    }

    fn in_the_trash(&self) -> PathBuf {
        self.workshop.home.path(".local/share/Trash/files/Draw.app")
    }
}

#[test]
fn a_bundle_goes_to_the_trash_with_its_identity_checked() {
    let mut bundles = Bundles::new();
    let item = bundles.find("Draw");
    assert_eq!(item.id, bundles.identify());
    assert!(!item.preselected && item.risk == Risk::Costly);
    assert!(matches!(item.size, Size::Exact(1..)), "{:?}", item.size);
    let Target::Path {
        path, root, method, ..
    } = &item.target
    else {
        panic!("{item:?}");
    };
    assert_eq!(*path, bundles.workshop.home.path(DRAW));
    assert_eq!(*root, bundles.workshop.home.path("Applications"));
    assert_eq!(*method, Method::Trash);

    let applied = bundles.apply(|_| {});
    assert_eq!(*applied.outcome(&bundles.identify()), Outcome::Trashed);
    assert!(bundles.in_the_trash().join("Contents/MacOS/draw").exists());
    assert!(!bundles.workshop.home.path(DRAW).exists());
}

#[test]
fn a_bundle_replaced_by_an_update_stays() {
    let mut bundles = Bundles::new();
    let applied = bundles.apply(|bundles| {
        let draw = bundles.workshop.home.path(DRAW);
        fs::rename(&draw, bundles.workshop.home.path("old")).unwrap();
        bundles.workshop.home.create_file(PROGRAM);
    });
    applied.explain_skip(&bundles.identify());
    assert!(bundles.workshop.home.path(PROGRAM).exists());
}

#[test]
fn a_bundle_updated_in_its_place_stays() {
    let mut bundles = Bundles::new();
    let applied = bundles.apply(|bundles| {
        bundles.installed.applications[0].version = Some("2.0".into());
    });
    let why = applied.explain_skip(&bundles.identify());
    assert!(why.contains("after an update"), "{why}");
    assert!(bundles.workshop.home.path(PROGRAM).exists());
}

#[test]
fn two_copies_with_one_identifier_are_two_items() {
    let mut bundles = Bundles::new();
    bundles
        .workshop
        .home
        .create_file("Applications/Draw Beta.app/Contents/MacOS/draw");
    bundles.add("Draw Beta", "com.acme.draw");
    assert_eq!(bundles.scan().items.len(), 2);
    let applied = bundles.apply(|_| {});
    assert_eq!(applied.report.trashed, 1);
    let beta = bundles.workshop.home.path("Applications/Draw Beta.app");
    assert!(beta.exists());
}

#[test]
fn what_belongs_to_another_account_or_to_macos_says_what_to_do() {
    let mut bundles = Bundles::new();
    bundles.installed.applications[0].locked = Some(Locked::OtherOwner);
    assert!(bundles.explain("Draw").contains("in the Finder"));
    bundles.installed.applications[0].locked = Some(Locked::System("it is a part of macOS"));
    assert_eq!(bundles.explain("Draw"), "it is a part of macOS");
}

#[test]
fn a_kept_folder_inside_forbids_the_removal() {
    let mut bundles = Bundles::new();
    let kept = bundles.workshop.home.path("Applications/Draw.app/Contents");
    bundles.workshop.keep.push(kept);
    let why = bundles.explain("Draw");
    assert!(
        why.contains("must stay") && !why.contains("uninstaller"),
        "{why}"
    );
}

#[test]
fn a_service_of_the_bundle_is_stopped_before_it() {
    let bundles = Bundles::new();
    bundles.write_agent(AGENT, "com.acme.draw.agent", PROGRAM);
    let plan = bundles.scan();
    let [draw, service] = &plan.items[..] else {
        panic!("{plan:?}");
    };
    assert_eq!(service.id, "service:com.acme.draw.agent");
    assert_eq!(draw.blocked_by, std::slice::from_ref(&service.id));
    let words = service.target.find_command_line().unwrap();
    let account = rustix::process::geteuid().as_raw();
    assert!(words[0].ends_with("launchctl"), "{words:?}");
    assert_eq!(
        words[1..],
        [
            "bootout".to_string(),
            format!("gui/{account}/com.acme.draw.agent")
        ]
    );
    for value in [AGENT, PROGRAM] {
        let value = bundles.workshop.home.path(value);
        let mut details = service.details.iter();
        assert!(details.any(|detail| detail.1 == value.to_str().unwrap()));
    }
    let view = bundles.view();
    assert_eq!(view.still_ok(service), Ok(()));
    assert_eq!(view.still_ok(draw), Ok(()));
    bundles.write_agent(
        AGENT,
        "com.acme.draw.agent",
        "Applications/Draw.app/Contents/Info.plist",
    );
    for item in [service, draw] {
        assert_eq!(
            view.still_ok(item).is_ok(),
            item.id == draw.id,
            "{}",
            item.id
        );
    }
    fs::remove_file(bundles.workshop.home.path(AGENT)).unwrap();
    for item in [service, draw] {
        assert!(view.still_ok(item).is_err(), "{}", item.id);
    }
}

#[test]
fn a_service_whose_name_could_mean_another_one_is_not_stopped() {
    for (label, other) in [
        ("com.apple.made-up", None),
        ("com.acme.draw agent", None),
        ("com.acme.draw/agent", None),
        ("-k", None),
        (
            "com.acme.agent",
            Some("home/Library/LaunchAgents/other.plist"),
        ),
        (
            "com.acme.agent",
            Some("system/Library/LaunchAgents/other.plist"),
        ),
    ] {
        let bundles = Bundles::new();
        bundles.write_agent(AGENT, label, PROGRAM);
        if let Some(other) = other {
            let outer = bundles.workshop.home.outer_folder().to_path_buf();
            let other = outer.join(other);
            fs::create_dir_all(other.parent().unwrap()).unwrap();
            let same = bundles.workshop.home.path(AGENT);
            let text = fs::read_to_string(same).unwrap();
            fs::write(other, text.replace(PROGRAM, "elsewhere")).unwrap();
        }
        let plan = bundles.scan();
        assert_eq!(plan.items.len(), 1, "{label}");
        assert!(plan.items[0].blocked_by.is_empty());
    }
}

#[test]
fn a_bundle_waits_until_it_is_closed_and_only_its_own_service_may_run() {
    let bundles = Bundles::new();
    let program = bundles.workshop.home.path(PROGRAM);
    fs::remove_file(&program).unwrap();
    assert!(
        Command::new("/bin/cp")
            .arg("/bin/sh")
            .arg(&program)
            .status()
            .unwrap()
            .success()
    );
    let mut running = Command::new(&program)
        .args(["-c", "read -r line"])
        .stdin(Stdio::piped())
        .current_dir("/")
        .spawn()
        .unwrap();
    let why = bundles.explain("Draw");
    bundles.write_agent(AGENT, "com.acme.draw.agent", PROGRAM);
    let with_its_service = bundles.explain("Draw");
    running.kill().unwrap();
    running.wait().unwrap();
    assert!(why.contains("is running"), "{why}");
    assert_eq!(with_its_service, "");
}
