use std::path::PathBuf;

use super::fixtures::{Removals, View};
use crate::applications::{
    Application, Identifier, Installed, Locked, RegistryKey, RegistryView, Source, TraceKind,
};
use crate::model::{Item, OwnerCommand, Plan, Risk, Size, State, Target};
use crate::safety::{Guard, System};

const FAMILY: &str = "Acme.Draw_0a1b2c3d4e5f6";

struct Registered {
    removals: Removals,
    applications: Vec<Application>,
    offers: Vec<(String, Target)>,
}

impl Registered {
    fn new() -> Self {
        Self {
            removals: Removals::of(Source::Registered),
            applications: Vec::new(),
            offers: Vec::new(),
        }
    }

    fn add(&mut self, name: &str, view: RegistryView) -> &mut Application {
        let key = RegistryKey {
            view,
            name: format!("{name}_is1"),
        };
        let target = make_target(OwnerCommand::RegisteredUninstaller, &key.write(), "1.0");
        self.offers.push((name.into(), target));
        self.applications.push(Application {
            version: Some("1.0".into()),
            identifiers: vec![Identifier::RegistryKey(key)],
            size: Size::Estimated(2_000),
            ..Application::new(Source::Registered, name.into())
        });
        self.applications.last_mut().unwrap()
    }

    fn add_from_the_store(&mut self) {
        let package = format!("{FAMILY}_full");
        let target = make_target(OwnerCommand::StoreRemove, &package, "1.0");
        self.offers.push(("Draw".into(), target));
        self.applications.push(Application {
            identifiers: vec![
                Identifier::StoreFamily(FAMILY.into()),
                Identifier::Package(package),
            ],
            ..Application::new(Source::Store, "Draw".into())
        });
    }

    fn view(&self) -> View {
        let installed = Installed {
            applications: self.applications.clone(),
            readable_traces: [TraceKind::StoreData].into(),
            ..Installed::default()
        };
        View {
            system: System::Windows,
            known: Some(installed),
            made_up_offers: self.offers.clone(),
            ..self.removals.view()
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
            State::Skipped(reason) | State::Protected(reason) => reason.text,
        }
    }
}

fn make_target(command: OwnerCommand, value: &str, version: &str) -> Target {
    Target::Owner {
        command,
        command_line: vec![r"C:\Draw\unins000.exe".into(), r#"/D="a b""#.into()],
        passed_on: Vec::new(),
        extra: vec![value.into()],
        place: None,
        also_changes: Vec::new(),
        shown: Some(format!("made-up\nDraw {version}")),
    }
}

fn find_detail<'a>(item: &'a Item, name: &str) -> &'a str {
    let mut details = item.details.iter();
    let detail = details.find(|(key, _)| key == name);
    detail.map_or("", |(_, value)| value)
}

#[test]
fn a_registered_application_says_what_opens_and_what_nobody_knows() {
    let mut registered = Registered::new();
    registered.add("Draw", RegistryView::Machine64);
    registered.add("Notes", RegistryView::User);
    let item = registered.find("Draw");
    assert_eq!(item.id, r"application:registered:HKLM64\Draw_is1");
    assert!(registered.find("Notes").id.contains("HKCU"));
    assert_eq!((item.risk, item.preselected), (Risk::Data, false));
    assert_eq!(item.size, Size::Estimated(2_000));
    assert_eq!(find_detail(&item, "What goes"), "Draw 1.0");
    for part in [
        "opens and asks",
        "restart the computer",
        "in a console shows nothing",
    ] {
        assert!(find_detail(&item, "Window").contains(part), "{part}");
    }
    assert_eq!(
        find_detail(&item, "Starts"),
        r#""C:\Draw\unins000.exe" /D="a b""#
    );
    assert!(find_detail(&item, "May go too").contains("Nobody can tell"));
    let mut reasons = item.list_reasons_not_ticked();
    assert!(reasons.any(|reason| reason.contains("does not know what")));
    assert_eq!(registered.view().still_ok(&item), Ok(()));
}

#[test]
fn one_name_in_two_views_of_the_registry_is_two_items() {
    let mut registered = Registered::new();
    for view in [RegistryView::Machine64, RegistryView::Machine32] {
        registered.add("Draw", view);
    }
    let plan = registered.scan();
    assert_eq!(plan.items.len(), 2);
    assert_ne!(plan.items[0].id, plan.items[1].id);
}

#[test]
fn another_command_or_version_refuses_what_was_shown() {
    let mut registered = Registered::new();
    registered.add("Draw", RegistryView::User);
    let item = registered.find("Draw");
    for (command, version) in [
        (OwnerCommand::RegisteredUninstaller, "2.0"),
        (OwnerCommand::MsiRemove, "1.0"),
    ] {
        registered.offers[0].1 = make_target(command, r"HKCU\Draw_is1", version);
        let refused = registered.view().still_ok(&item).unwrap_err();
        assert!(refused.contains("after an update"), "{refused}");
    }
    registered.applications.clear();
    let refused = registered.view().still_ok(&item).unwrap_err();
    assert!(refused.contains("not installed"), "{refused}");
}

#[test]
fn a_refused_uninstaller_leads_to_the_settings_of_windows() {
    let mut registered = Registered::new();
    registered.add("Draw", RegistryView::User);
    registered.offers.clear();
    let why = registered.explain("Draw");
    assert!(why.starts_with("made-up refusal"), "{why}");
    assert!(why.contains("Installed apps"), "{why}");
    registered.applications[0].locked = Some(Locked::NoUninstaller);
    assert_eq!(
        registered.explain("Draw"),
        "Windows knows no uninstaller for it"
    );
}

#[test]
fn a_store_application_loses_its_data_and_says_so() {
    let mut registered = Registered::new();
    let home = &registered.removals.workshop.home;
    home.create_file(&format!("AppData/Local/Packages/{FAMILY}/LocalState/notes"));
    registered.add_from_the_store();
    let item = registered.find("Draw");
    assert_eq!(item.id, format!("application:store:{FAMILY}"));
    assert_eq!(item.risk, Risk::Data);
    let first = item.list_reasons_not_ticked().next().unwrap();
    assert!(first.contains("keeps no copy"), "{first}");
    assert!(find_detail(&item, "May go too").contains("frameworks"));
    assert!(find_detail(&item, "Goes too").contains(FAMILY));
    assert_eq!(registered.scan().items.len(), 1);
}

#[test]
fn another_application_in_the_same_folder_forbids_the_removal() {
    let mut registered = Registered::new();
    let suite = registered.removals.workshop.home.create_folder("suite");
    let inside = registered
        .removals
        .workshop
        .home
        .create_folder("suite/notes");
    registered.add("Draw", RegistryView::User).place = Some(suite);
    registered.add("Notes", RegistryView::User).place = Some(inside);
    let why = registered.explain("Draw");
    assert!(why.contains("'Notes' is installed there"), "{why}");
    assert_eq!(registered.explain("Notes"), "");
}

#[test]
fn a_program_that_runs_from_its_folder_must_be_closed_first() {
    let mut registered = Registered::new();
    let own: PathBuf = std::env::current_exe().unwrap();
    registered.add("Draw", RegistryView::User).place = own.parent().map(Into::into);
    let why = registered.explain("Draw");
    assert!(why.contains("is running"), "{why}");
}

#[test]
fn without_a_folder_in_the_registry_the_one_of_the_uninstaller_is_checked() {
    let mut registered = Registered::new();
    registered.add("Draw", RegistryView::User);
    assert_eq!(registered.explain("Draw"), "");
    let own: PathBuf = std::env::current_exe().unwrap();
    let Target::Owner { command_line, .. } = &mut registered.offers[0].1 else {
        panic!("{:?}", registered.offers);
    };
    *command_line = vec![format!(r"{}\unins000.exe", own.parent().unwrap().display())];
    let why = registered.explain("Draw");
    assert!(why.contains("is running"), "{why}");
}

#[test]
fn both_the_folder_of_the_key_and_the_one_of_the_uninstaller_are_checked() {
    let mut registered = Registered::new();
    let home = &registered.removals.workshop.home;
    let [named, used, notes] = ["named", "used", "used/notes"].map(|name| home.create_folder(name));
    registered.add("Draw", RegistryView::User).place = Some(named);
    let Target::Owner { command_line, .. } = &mut registered.offers[0].1 else {
        panic!("{:?}", registered.offers);
    };
    *command_line = vec![format!(r"{}\unins000.exe", used.display())];
    assert_eq!(registered.explain("Draw"), "");
    registered.add("Notes", RegistryView::User).place = Some(notes);
    let why = registered.explain("Draw");
    assert!(why.contains("'Notes' is installed there"), "{why}");
}
