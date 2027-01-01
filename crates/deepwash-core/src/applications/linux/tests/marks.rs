use crate::applications::linux::list;
use crate::applications::tests::machine::{OWNERS_OF_THE_SYSTEM, TestMachine, find};
use crate::applications::{Application, Installed, Locked, Marking};
use crate::exec::{DEBIAN_OWNERS, DEBIAN_PACKAGES, DEBIAN_PACKAGES_CHOSEN_BY_HAND, SNAPS};

const SNAP_LIST: &str = include_str!("../../../../tests/fixtures/applications/snap-2.78-list.txt");

pub fn write_package(name: &str, marks: &str) -> String {
    format!("{name}\t1\t10\tinstalled\t{marks}\tAcme <packages@acme.example>\n")
}

pub fn list_debian(mut machine: TestMachine, packages: &str, owners: &str) -> Installed {
    machine.answer(&DEBIAN_PACKAGES, packages);
    machine.answer(&DEBIAN_PACKAGES_CHOSEN_BY_HAND, "");
    machine.answer(&DEBIAN_OWNERS, &format!("{OWNERS_OF_THE_SYSTEM}{owners}"));
    machine.list(list)
}

pub fn is_locked(application: &Application) -> bool {
    matches!(application.locked, Some(Locked::System(_)))
}

#[test]
fn what_dpkg_marks_is_protected() {
    for (marks, wanted) in [
        ("no\tno\toptional", false),
        ("no\t\toptional", false),
        ("no\tno\t", false),
        ("yes\tno\toptional", true),
        ("no\tyes\toptional", true),
        ("no\tno\trequired", true),
        ("\tno\toptional", true),
        ("perhaps\tno\toptional", true),
    ] {
        let package = write_package("acme-draw", marks);
        let installed = list_debian(TestMachine::new(), &package, "");
        assert_eq!(is_locked(&installed.others[0]), wanted, "{marks}");
    }
}

#[test]
fn a_part_that_the_running_desktop_calls_compulsory_is_protected() {
    const GNOME: &str = "<compulsory_for_desktop>GNOME</compulsory_for_desktop>";
    const TWO: &str = "<compulsory_for_desktop>XFCE</compulsory_for_desktop>\n\
        <compulsory_for_desktop>GNOME</compulsory_for_desktop>";
    for (content, running, wanted) in [
        (GNOME, Some("ubuntu:GNOME"), true),
        (GNOME, Some("gnome"), true),
        (TWO, Some("GNOME"), true),
        (GNOME, Some("KDE"), false),
        (GNOME, Some(""), true),
        (GNOME, None, true),
        ("<project_group>GNOME</project_group>", Some("GNOME"), false),
    ] {
        let mut machine = TestMachine::new();
        machine.write("usr/share/metainfo/acme.metainfo.xml", content);
        let running = running.map(|name| ("XDG_CURRENT_DESKTOP", name.to_string()));
        machine.variables.extend(running);
        let package = write_package("acme-files", "no\tno\toptional");
        let owner = "acme-files: {root}/usr/share/metainfo/acme.metainfo.xml\n";
        let installed = list_debian(machine, &package, owner);
        let marking = installed.others[0].marking;
        let is_part = matches!(marking, Marking::Needed(reason) if reason.contains("your desktop"));
        assert_eq!(is_part, wanted, "{content}");
    }
}

#[test]
fn a_snap_that_the_others_need_is_protected() {
    let mut machine = TestMachine::new();
    machine.answer(&SNAPS, SNAP_LIST);
    let installed = machine.list(list);
    for (name, wanted) in [("base24", true), ("snapd", true), ("acme-draw", false)] {
        assert_eq!(is_locked(find(&installed.others, name)), wanted, "{name}");
    }
}
