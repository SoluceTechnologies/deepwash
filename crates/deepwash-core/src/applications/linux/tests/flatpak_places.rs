use std::path::PathBuf;

use crate::applications::linux::list;
use crate::applications::tests::machine::{TestMachine, find};
use crate::applications::{Locked, Source, TraceKind};

const DRAW: &str = "app/org.acme.Draw/x86_64/stable";

fn deploy(machine: &TestMachine, installation: &str) -> PathBuf {
    let branch = format!("{installation}/{DRAW}");
    machine.write(&format!("{branch}/0a1b/deploy"), "");
    machine.link(&format!("{branch}/active"), "0a1b");
    machine.root.join(branch).join("0a1b")
}

#[test]
fn the_place_of_an_application_is_the_folder_of_its_deployment() {
    let machine = TestMachine::new();
    let deployed = deploy(&machine, "var/lib/flatpak");
    let installed = machine.list(list);
    let draw = find(&installed.applications, "org.acme.Draw");
    assert_eq!(draw.place, Some(deployed));
}

#[test]
fn an_installation_that_only_the_terminal_of_a_snap_sees_is_read_and_locked() {
    let machine = TestMachine::new();
    deploy(&machine, "var/lib/flatpak");
    let inside = deploy(&machine, "home/lena/snap/editor/97/.local/share/flatpak");
    machine.link("home/lena/snap/editor/current", "97");
    machine.write("home/lena/snap/other/common/file", "");
    let installed = machine.list(list);
    assert!(installed.can_tell_what_is_gone(TraceKind::FlatpakData));
    let entries = installed.applications.iter();
    let own: Vec<_> = entries
        .filter(|entry| entry.source == Source::Flatpak { user: true })
        .collect();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].place, Some(inside));
    assert_eq!(own[0].locked, Some(Locked::NoUninstaller));
}

#[test]
fn a_link_to_a_revision_that_snap_removed_is_no_doubt() {
    let machine = TestMachine::new();
    deploy(&machine, "var/lib/flatpak");
    machine.write("home/lena/snap/editor/common/file", "");
    machine.link("home/lena/snap/editor/current", "97");
    machine.link("home/lena/snap/gone", "/media/gone/snap");
    let installed = machine.list(list);
    assert!(
        installed.can_tell_what_is_gone(TraceKind::FlatpakData),
        "{:?}",
        installed.unreadable
    );
}
