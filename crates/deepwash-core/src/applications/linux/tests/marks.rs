use crate::applications::linux::list;
use crate::applications::tests::machine::{OWNERS_OF_THE_SYSTEM, TestMachine, find};
use crate::applications::{Application, Installed, Locked, Marking};
use crate::exec::{DEBIAN_OWNERS, DEBIAN_PACKAGES, DEBIAN_PACKAGES_CHOSEN_BY_HAND, SNAPS};
use crate::safety::NEEDED_FILES;

const SNAP_LIST: &str = include_str!("../../../../tests/fixtures/applications/snap-2.78-list.txt");

fn write_package(name: &str, marks: &str) -> String {
    format!("{name}\t1\t10\tinstalled\t{marks}\tAcme <packages@acme.example>\n")
}

fn list_debian(mut machine: TestMachine, packages: &str, owners: &str) -> Installed {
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
fn the_owner_of_every_needed_file_is_protected() {
    for (row, place) in NEEDED_FILES.iter().flat_map(|needed| {
        needed
            .places
            .iter()
            .map(move |place| (needed.reason, place))
    }) {
        let mut machine = TestMachine::new();
        let place = place
            .replace("{shell}", "acme-shell")
            .replace("{deepwash}", "opt/deepwash/deepwash")
            .replace("{kernel}", "7.0.0-made-up")
            .replace('*', "acme.desktop");
        let file = machine.write(place.trim_start_matches('/'), "");
        machine.own_program = Some(file.clone());
        if place == "acme-shell" {
            machine.shell = Some("/acme-shell".into());
        }
        let owner = format!("acme-needed: {}\n", file.display());
        let packages = write_package("acme-needed", "no\tno\toptional")
            + &write_package("acme-draw", "no\tno\toptional");
        let installed = list_debian(machine, &packages, &owner);
        let needed = find(&installed.others, "acme-needed");
        assert!(is_locked(needed), "{row}: {place}");
        let other = find(&installed.others, "acme-draw");
        assert_eq!(other.locked, None, "{row}: {place}");
    }
}

#[test]
fn a_needed_file_without_an_owner_leaves_everything_protected() {
    let package = write_package("acme-draw", "no\tno\toptional");
    let list_with = |machine: TestMachine, missing_owner: &str| {
        let owners = OWNERS_OF_THE_SYSTEM.lines();
        let owners = owners.filter(|line| !line.trim().starts_with(missing_owner));
        let owners: String = owners.map(|line| format!("{line}\n")).collect();
        let mut machine = machine;
        machine.answer(&DEBIAN_PACKAGES, &package);
        machine.answer(&DEBIAN_PACKAGES_CHOSEN_BY_HAND, "");
        machine.answer(&DEBIAN_OWNERS, &owners);
        machine.list(list).others[0].marking
    };
    assert_eq!(list_with(TestMachine::new(), "nobody"), Marking::Ordinary);
    for owner in ["apt", "acme-kernel", "acme-shell"] {
        let marking = list_with(TestMachine::new(), owner);
        assert_eq!(marking, Marking::Unknown, "{owner}");
    }
    let mut without_shell = TestMachine::new();
    without_shell.shell = None;
    assert_eq!(list_with(without_shell, "nobody"), Marking::Unknown);
    for (place, wanted) in [
        ("usr/bin/sudo", Marking::Unknown),
        ("sbin/init", Marking::Unknown),
        (
            "etc/systemd/system/display-manager.service",
            Marking::Unknown,
        ),
        ("usr/share/wayland-sessions/own.desktop", Marking::Ordinary),
    ] {
        let machine = TestMachine::new();
        machine.write(place, "");
        assert_eq!(list_with(machine, "nobody"), wanted, "{place}");
    }
}

#[test]
fn the_shell_is_found_under_both_of_its_names() {
    let package = write_package("zsh", "no\tno\toptional");
    for (entry, recorded) in [
        ("/usr/bin/zsh", "/bin/zsh"),
        ("/bin/zsh", "/usr/bin/zsh"),
        ("/opt/shells/zsh", "/opt/shells/zsh"),
    ] {
        let mut machine = TestMachine::new();
        machine.shell = Some(entry.into());
        let owner = format!("zsh: {{root}}{recorded}\n");
        let installed = list_debian(machine, &package, &owner);
        assert!(
            matches!(installed.others[0].marking, Marking::Needed(reason) if reason.contains("shell")),
            "{entry}"
        );
    }
}

#[test]
fn the_package_behind_the_link_of_a_needed_file_is_protected() {
    let machine = TestMachine::new();
    machine.write("usr/lib/acme/sudo", "");
    machine.link("usr/bin/sudo", "../lib/acme/sudo");
    let package = write_package("acme-rights", "no\tno\toptional");
    let owner = "acme-rights: {root}/usr/lib/acme/sudo\n";
    let installed = list_debian(machine, &package, owner);
    assert!(is_locked(&installed.others[0]));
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
fn without_the_owners_of_the_needed_files_everything_is_protected() {
    let package = write_package("acme-draw", "no\tno\toptional");
    let mut failing = TestMachine::new();
    failing.answer(&DEBIAN_PACKAGES, &package);
    failing.fail(&DEBIAN_OWNERS);
    let mut without_kernel = TestMachine::new();
    without_kernel.write("proc/sys/kernel/osrelease", "");
    without_kernel.answer(&DEBIAN_PACKAGES, &package);
    without_kernel.answer(&DEBIAN_OWNERS, OWNERS_OF_THE_SYSTEM);
    for machine in [failing, without_kernel] {
        let installed = machine.list(list);
        assert_eq!(installed.others[0].marking, Marking::Unknown);
        assert!(is_locked(&installed.others[0]));
        assert!(!installed.unreadable.is_empty());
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
