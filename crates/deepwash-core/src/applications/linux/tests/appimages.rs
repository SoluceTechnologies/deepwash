use crate::applications::linux::list;
use crate::applications::tests::machine::{TestMachine, list_names};
use crate::applications::{Installed, Source};

const IMAGE: &[u8] = b"\x7fELF\x02\x01\x01\x00AI\x02\x00 and more";
const PROGRAM: &[u8] = b"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00 and more";

fn list_problems(installed: &Installed) -> Vec<&str> {
    let problems = installed.unreadable.iter();
    let of_a_source = problems.filter(|problem| problem.source.is_some());
    of_a_source.map(|problem| problem.why.as_str()).collect()
}

#[test]
fn an_appimage_is_known_by_its_mark_and_not_by_its_name() {
    let machine = TestMachine::new();
    machine.write("home/lena/Applications/Draw-2.1.AppImage", IMAGE);
    machine.write("home/lena/Applications/Fake.AppImage", PROGRAM);
    machine.write("home/lena/Applications/Short.AppImage", "AI");
    machine.write("home/lena/.local/bin/notes", IMAGE);
    let installed = machine.list(list);
    assert_eq!(list_problems(&installed), [""; 0]);
    assert_eq!(list_names(&installed.applications), ["Draw-2.1", "notes"]);
    let draw = &installed.applications[0];
    assert_eq!(draw.source, Source::AppImage);
    assert_eq!(draw.identifiers, []);
    assert_eq!(draw.locked, None);
}

#[test]
fn an_appimage_of_a_desktop_entry_is_listed_once_with_its_name() {
    let machine = TestMachine::new();
    let image = machine.write("opt/images/draw", IMAGE);
    let entry = format!("Exec=env A=b \"{}\" %U", image.display());
    machine.add_entry(
        "home/lena/.local/share/applications/draw.desktop",
        "Draw",
        &entry,
    );
    machine.link("home/lena/.local/bin/draw", &image);
    let installed = machine.list(list);
    assert_eq!(list_problems(&installed), [""; 0]);
    assert_eq!(list_names(&installed.applications), ["Draw"]);
    assert_eq!(installed.applications[0].place, Some(image));
}

#[test]
fn a_server_is_never_asked_about_an_appimage() {
    let mut machine = TestMachine::new();
    machine.mount_a_server("mnt/share");
    let image = machine.write("mnt/share/draw", IMAGE);
    machine.link("home/lena/.local/bin/draw", &image);
    let installed = machine.list(list);
    assert_eq!(installed.applications, []);
    assert!(list_problems(&installed)[0].contains("on a server"));
}

#[test]
fn an_entry_that_leads_nowhere_is_no_problem() {
    let machine = TestMachine::new();
    machine.add_entry(
        "home/lena/.local/share/applications/gone.desktop",
        "Gone",
        "Exec=/opt/gone/app",
    );
    machine.link("home/lena/.local/bin/gone", "/opt/gone/app");
    let installed = machine.list(list);
    assert_eq!(list_problems(&installed), [""; 0]);
    assert_eq!(installed.applications, []);
    assert_eq!(list_names(&installed.others), ["Gone"]);
}

#[test]
fn every_full_path_that_an_entry_starts_is_a_place() {
    let machine = TestMachine::new();
    let image = machine.write("opt/images/draw", IMAGE);
    for (file, name, command) in [
        (
            "tool",
            "Tool",
            "env A=b /opt/run --now /home/x/snap/draw/tool",
        ),
        (
            "draw",
            "Draw",
            &format!("{} /srv/drawings", image.display()),
        ),
    ] {
        machine.add_entry(
            &format!("home/lena/.local/share/applications/{file}.desktop"),
            name,
            &format!("Exec={command}"),
        );
    }
    let installed = machine.list(list);
    let places = |name: &str| -> Vec<&str> {
        let entries = installed.others.iter().filter(|entry| entry.name == name);
        let places = entries.filter_map(|entry| entry.place.as_deref()?.to_str());
        places.collect()
    };
    assert_eq!(places("Tool"), ["/opt/run", "/home/x/snap/draw/tool"]);
    assert_eq!(places("Draw"), ["/srv/drawings"]);
    assert_eq!(list_names(&installed.applications), ["Draw"]);
}
