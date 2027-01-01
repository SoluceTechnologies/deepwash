use crate::applications::linux::list;
use crate::applications::tests::machine::{TestMachine, find};
use crate::applications::{Application, Installed, Locked, Marking};
use crate::exec::{
    DEBIAN_OWNERS, DEBIAN_PACKAGES, DEBIAN_PACKAGES_CHOSEN_BY_HAND, PACMAN_OWNERS, PACMAN_PACKAGES,
    RPM_OWNERS, RPM_PACKAGES, SNAPS,
};
use crate::safety::tests::packages::read_hostile_packages;

const PACMAN_ANSWER: &str =
    include_str!("../../../../tests/fixtures/applications/pacman-from-its-manual-packages.txt");
const SNAP_LIST: &str = include_str!("../../../../tests/fixtures/applications/snap-2.78-list.txt");
const PACKAGE_MANAGER: &str = "apt: {root}/usr/bin/apt-get\n";

fn write_package(name: &str, marks: &str) -> String {
    format!("{name}\t1\t10\tinstalled\t{marks}\tAcme <packages@acme.example>\n")
}

fn list_debian(mut machine: TestMachine, packages: &str, owners: &str) -> Installed {
    machine.answer(&DEBIAN_PACKAGES, packages);
    machine.answer(&DEBIAN_PACKAGES_CHOSEN_BY_HAND, "");
    machine.answer(&DEBIAN_OWNERS, &format!("{PACKAGE_MANAGER}{owners}"));
    machine.list(list)
}

fn is_locked(application: &Application) -> bool {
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
    for hostile in read_hostile_packages() {
        if hostile.table != "file" {
            continue;
        }
        let mut machine = TestMachine::new();
        let place = machine.write(hostile.name.trim_start_matches('/'), "");
        match hostile.row {
            "{shell}" => machine.shell = Some(place.clone()),
            "{deepwash}" => machine.own_program = Some(place.clone()),
            _ => {}
        }
        let owner = format!("acme-needed: {}\n", place.display());
        let packages = write_package("acme-needed", "no\tno\toptional")
            + &write_package("acme-draw", "no\tno\toptional");
        let installed = list_debian(machine, &packages, &owner);
        let needed = find(&installed.others, "acme-needed");
        assert!(is_locked(needed), "{}", hostile.row);
        let other = find(&installed.others, "acme-draw");
        assert_eq!(other.locked, None, "{}", hostile.row);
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
fn a_part_that_the_desktop_calls_compulsory_is_protected() {
    for (content, wanted) in [
        (
            "<compulsory_for_desktop>GNOME</compulsory_for_desktop>",
            true,
        ),
        ("<project_group>GNOME</project_group>", false),
    ] {
        let machine = TestMachine::new();
        machine.write("usr/share/metainfo/acme.metainfo.xml", content);
        let package = write_package("acme-files", "no\tno\toptional");
        let owner = "acme-files: {root}/usr/share/metainfo/acme.metainfo.xml\n";
        let installed = list_debian(machine, &package, owner);
        assert_eq!(is_locked(&installed.others[0]), wanted);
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
    without_kernel.answer(&DEBIAN_OWNERS, PACKAGE_MANAGER);
    for machine in [failing, without_kernel] {
        let installed = machine.list(list);
        assert_eq!(installed.others[0].marking, Marking::Unknown);
        assert!(is_locked(&installed.others[0]));
        assert!(!installed.unreadable.is_empty());
    }
}

fn list_rpm(files: &[(&str, &str)]) -> Installed {
    let mut machine = TestMachine::new();
    for (place, content) in files {
        machine.write(place, content);
    }
    machine.answer(
        &RPM_PACKAGES,
        "acme-core\tnoarch\t1\t10\tAcme\nacme-draw\tnoarch\t1\t10\tAcme\n",
    );
    machine.answer(&RPM_OWNERS, "rpm\tx86_64\t{root}/usr/bin/rpm\n");
    machine.list(list)
}

#[test]
fn what_dnf_and_zypper_mark_is_protected() {
    let dnf = [("etc/dnf/protected.d/acme.conf", "# made up\n acme-core \n")];
    let zypper = [
        ("usr/bin/zypper", ""),
        ("etc/zypp/systemCheck", "# made up\nrequires:glibc\n"),
        ("etc/zypp/systemCheck.d/acme.check", "requires: acme-core\n"),
    ];
    for files in [dnf.as_slice(), &zypper] {
        let installed = list_rpm(files);
        assert!(is_locked(find(&installed.others, "acme-core.noarch")));
        assert_eq!(find(&installed.others, "acme-draw.noarch").locked, None);
    }
}

#[test]
fn a_package_manager_that_marks_nothing_leaves_everything_protected() {
    for files in [
        [].as_slice(),
        &[("etc/dnf/protected.d/acme.conf", "")],
        &[("usr/bin/zypper", ""), ("etc/dnf/protected.d/a.conf", "a")],
    ] {
        let installed = list_rpm(files);
        assert!(installed.others.iter().all(is_locked), "{files:?}");
    }
}

#[test]
fn the_base_of_pacman_is_protected() {
    let in_a_group = PACMAN_ANSWER
        .replace("Name            : base\n", "Name            : basis\n")
        .replacen("Groups          : None", "Groups          : tools base", 1);
    let without_base = in_a_group.replace("tools base", "tools");
    for (answer, editor, pacman) in [
        (PACMAN_ANSWER.to_string(), false, true),
        (in_a_group, true, true),
        (without_base, true, true),
    ] {
        let mut machine = TestMachine::new();
        machine.answer(&PACMAN_PACKAGES, &answer);
        machine.answer(
            &PACMAN_OWNERS,
            "{root}/usr/bin/pacman is owned by pacman 7.1.0-1\n",
        );
        let installed = machine.list(list);
        assert_eq!(is_locked(find(&installed.others, "acme-editor")), editor);
        assert_eq!(is_locked(find(&installed.others, "pacman")), pacman);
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
