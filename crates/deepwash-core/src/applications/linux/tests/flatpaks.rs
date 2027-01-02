use std::fs;

use crate::applications::linux::flatpak_deployment::read_deployment;
use crate::applications::linux::list;
use crate::applications::tests::machine::{TestMachine, find, list_names};
use crate::applications::{Identifier, Installed, Locked, Source, TraceKind};
use crate::model::Size;

const SYSTEM: &str = "var/lib/flatpak";
const OWN: &str = "home/lena/.local/share/flatpak";

fn write_deployment(origin: &str, version: &str, size: u64) -> Vec<u8> {
    let pad = |content: &mut Vec<u8>| content.resize(content.len().next_multiple_of(8), 0);
    let mut content = format!("{origin}\0").into_bytes();
    let mut ends = vec![content.len()];
    content.extend(b"0123456789abcdef\0");
    ends.extend([content.len(), content.len()]);
    pad(&mut content);
    content.extend(size.to_be_bytes());
    for (key, value) in [("appdata-name", "Shown"), ("appdata-version", version)] {
        content.extend(format!("{key}\0").bytes());
        pad(&mut content);
        content.extend(format!("{value}\0\0s").bytes());
        pad(&mut content);
    }
    let last_end = content.len() - 1;
    content.push(last_end as u8);
    content.extend(ends.iter().rev().map(|end| *end as u8));
    assert!(content.len() < 256);
    content
}

fn deploy(machine: &TestMachine, installation: &str, reference: &str, deployment: &[u8]) {
    let branch = format!("{installation}/app/{reference}");
    machine.write(&format!("{branch}/0a1b/deploy"), deployment);
    machine.link(&format!("{branch}/active"), "0a1b");
}

fn can_tell(installed: &Installed) -> bool {
    installed.can_tell_what_is_gone(TraceKind::FlatpakData)
}

#[test]
fn the_deployment_of_an_application_is_read() {
    let content = write_deployment("flathub", "2.1", 598_776_320);
    let deployment = read_deployment(&content);
    assert_eq!(deployment.origin.as_deref(), Some("flathub"));
    assert_eq!(deployment.version.as_deref(), Some("2.1"));
    assert_eq!(deployment.name.as_deref(), Some("Shown"));
    assert_eq!(deployment.size, Size::Estimated(598_776_320));
    for length in 0..content.len() {
        read_deployment(&content[..length]);
    }
    let absurd = read_deployment(&write_deployment("flathub", "2.1", u64::MAX));
    assert_eq!(absurd.size, Size::Unknown);
}

#[test]
fn the_folders_of_both_installations_are_read() {
    let machine = TestMachine::new();
    let content = write_deployment("flathub", "2.1", 50_000);
    deploy(&machine, SYSTEM, "org.acme.Draw/x86_64/stable", &content);
    machine.link(
        &format!("{SYSTEM}/app/org.acme.Draw/current"),
        "x86_64/stable",
    );
    machine.add_entry(
        &format!(
            "{SYSTEM}/app/org.acme.Draw/x86_64/stable/active/export/share/applications/org.acme.Draw.desktop"
        ),
        "Acme Draw",
        "",
    );
    deploy(&machine, OWN, "org.acme.Draw/x86_64/stable", &content);
    let installed = machine.list(list);
    assert!(can_tell(&installed), "{installed:?}");
    assert_eq!(list_names(&installed.applications), ["Acme Draw", "Shown"]);
    let draw = find(&installed.applications, "Acme Draw");
    assert_eq!(draw.source, Source::Flatpak { user: false });
    assert_eq!(draw.publisher.as_deref(), Some("flathub"));
    assert_eq!(draw.locked, None);
    assert_eq!(
        draw.identifiers,
        [
            Identifier::FlatpakId("org.acme.Draw".into()),
            Identifier::Package("org.acme.Draw/x86_64/stable".into()),
        ]
    );
    let own = find(&installed.applications, "Shown");
    assert_eq!(own.source, Source::Flatpak { user: true });
}

#[test]
fn the_variables_and_the_settings_of_flatpak_add_their_folders_to_the_usual_ones() {
    let mut machine = TestMachine::new();
    for (folder, name) in [
        ("disk/system", "org.acme.System"),
        ("disk/own", "org.acme.Own"),
        ("disk/extra", "org.acme.Extra"),
        (SYSTEM, "org.acme.UsualSystem"),
        (OWN, "org.acme.UsualOwn"),
    ] {
        deploy(&machine, folder, &format!("{name}/x86_64/stable"), b"");
    }
    let root = machine.root.display().to_string();
    let extra = format!("[Installation \"extra\"]\nPath={root}/disk/extra\n");
    machine.write("disk/settings/installations.d/extra.conf", extra);
    machine.variables = vec![
        ("FLATPAK_SYSTEM_DIR", format!("{root}/disk/system")),
        ("FLATPAK_USER_DIR", format!("{root}/disk/own")),
        ("FLATPAK_CONFIG_DIR", format!("{root}/disk/settings")),
    ];
    let installed = machine.list(list);
    assert!(can_tell(&installed), "{installed:?}");
    for (name, locked) in [
        ("org.acme.Extra", Some(Locked::NoUninstaller)),
        ("org.acme.Own", None),
        ("org.acme.System", None),
        ("org.acme.UsualOwn", Some(Locked::NoUninstaller)),
        ("org.acme.UsualSystem", Some(Locked::NoUninstaller)),
    ] {
        let found = find(&installed.applications, name);
        assert_eq!(found.locked, locked, "{name}");
    }
}

#[test]
fn a_terminal_that_moves_the_data_folder_hides_no_installation() {
    let mut machine = TestMachine::new();
    deploy(&machine, OWN, "org.acme.Draw/x86_64/stable", b"");
    let moved = machine.home.join("snap/acme/1/.local/share");
    fs::create_dir_all(&moved).unwrap();
    machine.variables = vec![("XDG_DATA_HOME", moved.display().to_string())];
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["org.acme.Draw"]);
    assert!(can_tell(&installed), "{installed:?}");
}

#[test]
fn a_named_installation_that_is_not_there_is_a_doubt() {
    let gone = "/media/gone/flatpak";
    for variable in ["FLATPAK_SYSTEM_DIR", "FLATPAK_USER_DIR", "XDG_DATA_HOME"] {
        let mut machine = TestMachine::new();
        machine.variables = vec![(variable, gone.into())];
        assert!(!can_tell(&machine.list(list)), "{variable}");
    }
    let machine = TestMachine::new();
    let extra = format!("[Installation \"extra\"]\nPath={gone}\n");
    machine.write("etc/flatpak/installations.d/extra.conf", extra);
    assert!(!can_tell(&machine.list(list)));
}

#[test]
fn an_installation_behind_a_link_that_leads_nowhere_is_a_doubt() {
    for link in [
        OWN.to_string(),
        format!("{OWN}/app"),
        SYSTEM.to_string(),
        format!("{SYSTEM}/app/org.acme.Draw/x86_64/stable/active"),
    ] {
        let machine = TestMachine::new();
        machine.link(&link, "/media/gone/flatpak");
        assert!(!can_tell(&machine.list(list)), "{link}");
    }
}

#[test]
fn data_is_a_doubt_when_there_is_no_installation_at_all() {
    let machine = TestMachine::new();
    assert!(can_tell(&machine.list(list)));
    fs::create_dir_all(machine.home.join(".var/app/org.acme.Gone")).unwrap();
    assert!(!can_tell(&machine.list(list)));
    fs::create_dir_all(machine.root.join(SYSTEM).join("app")).unwrap();
    assert!(can_tell(&machine.list(list)));
}

#[test]
fn an_installation_that_cannot_be_read_is_a_doubt_and_keeps_the_others() {
    let machine = TestMachine::new();
    deploy(&machine, SYSTEM, "org.acme.Draw/x86_64/stable", b"");
    deploy(&machine, SYSTEM, "--unused/x86_64/stable", b"");
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["org.acme.Draw"]);
    assert!(!can_tell(&installed));
    let mut machine = TestMachine::new();
    deploy(&machine, SYSTEM, "org.acme.Draw/x86_64/stable", b"");
    machine.mount_a_server(&format!("{OWN}/app"));
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["org.acme.Draw"]);
    assert!(!can_tell(&installed));
}

#[test]
fn a_reference_that_is_not_deployed_is_not_installed() {
    let machine = TestMachine::new();
    fs::create_dir_all(
        machine
            .root
            .join(SYSTEM)
            .join("app/org.acme.Gone/x86_64/stable"),
    )
    .unwrap();
    let installed = machine.list(list);
    assert_eq!(installed.applications, []);
    assert!(can_tell(&installed));
}

#[test]
fn an_empty_place_of_a_named_installation_is_a_doubt() {
    for (inside, is_known) in [
        ("", false),
        ("lost+found", false),
        ("repo", true),
        ("app", true),
    ] {
        let machine = TestMachine::new();
        let place = machine.root.join("media/disk");
        fs::create_dir_all(place.join(inside)).unwrap();
        let extra = format!("[Installation \"extra\"]\nPath={}\n", place.display());
        machine.write("etc/flatpak/installations.d/extra.conf", extra);
        let installed = machine.list(list);
        assert_eq!(can_tell(&installed), is_known, "{inside}");
    }
    let machine = TestMachine::new();
    fs::create_dir_all(machine.root.join(SYSTEM)).unwrap();
    assert!(can_tell(&machine.list(list)));
}
