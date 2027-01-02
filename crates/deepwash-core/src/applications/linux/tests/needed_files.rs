use super::marks::{is_locked, list_debian, write_package};
use crate::applications::linux::list;
use crate::applications::tests::machine::{OWNERS_OF_THE_SYSTEM, TestMachine, find};
use crate::applications::{Installed, Marking};
use crate::exec::{DEBIAN_OWNERS, DEBIAN_PACKAGES, DEBIAN_PACKAGES_CHOSEN_BY_HAND};
use crate::safety::NEEDED_FILES;

const ORDINARY: &str = "no\tno\toptional";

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

fn list_without_the_owner(
    mut machine: TestMachine,
    missing_owner: &str,
    names: &[&str],
    more_owners: &str,
) -> Installed {
    let packages = names.iter().map(|name| write_package(name, ORDINARY));
    let owners = OWNERS_OF_THE_SYSTEM.lines();
    let owners = owners.filter(|line| !line.trim().starts_with(missing_owner));
    let owners: String = owners.map(|line| format!("{line}\n")).collect();
    machine.answer(&DEBIAN_PACKAGES, &packages.collect::<String>());
    machine.answer(&DEBIAN_PACKAGES_CHOSEN_BY_HAND, "");
    machine.answer(&DEBIAN_OWNERS, &format!("{owners}{more_owners}"));
    machine.list(list)
}

fn list_locked(installed: &Installed) -> Vec<&str> {
    let others = installed.others.iter();
    let locked = others.filter(|found| is_locked(found));
    locked.map(|found| found.name.as_str()).collect()
}

#[test]
fn an_owner_is_found_under_both_spellings_of_a_folder_that_was_merged() {
    for (link, file, recorded) in [
        (
            "etc/systemd/system/display-manager.service",
            "usr/lib/systemd/system/acme.service",
            "/lib/systemd/system/acme.service",
        ),
        (
            "etc/systemd/system/display-manager.service",
            "lib/systemd/system/acme.service",
            "/usr/lib/systemd/system/acme.service",
        ),
        ("usr/bin/sudo", "usr/sbin/real-sudo", "/sbin/real-sudo"),
        ("usr/bin/sudo", "usr/lib64/real-sudo", "/lib64/real-sudo"),
    ] {
        let machine = TestMachine::new();
        machine.write(file, "");
        machine.link(link, machine.root.join(file));
        let owner = format!("acme-needed: {{root}}{recorded}\n");
        let names = ["acme-needed", "acme-draw"];
        let installed = list_without_the_owner(machine, "nobody", &names, &owner);
        assert_eq!(list_locked(&installed), ["acme-needed"], "{recorded}");
    }
}

#[test]
fn a_needed_file_that_somebody_built_locks_nothing() {
    for place in [
        "usr/bin/sudo",
        "sbin/init",
        "etc/systemd/system/display-manager.service",
        "usr/share/wayland-sessions/own.desktop",
    ] {
        let machine = TestMachine::new();
        machine.write(place, "");
        let installed = list_without_the_owner(machine, "nobody", &["acme-draw"], "");
        assert_eq!(list_locked(&installed), [""; 0], "{place}");
    }
}

#[test]
fn without_the_owner_of_the_package_manager_everything_is_locked() {
    let installed = list_without_the_owner(TestMachine::new(), "apt", &["acme-draw"], "");
    assert_eq!(installed.others[0].marking, Marking::Unknown);
}

#[test]
fn without_the_folder_of_the_running_kernel_every_kernel_is_locked() {
    let machine = TestMachine::new();
    machine.write("usr/lib/modules/7.1.0-new/pkgbase", "");
    machine.write("boot/vmlinuz-old", "");
    let installed = list_without_the_owner(
        machine,
        "acme-kernel",
        &["acme-new-kernel", "acme-old-kernel", "acme-draw"],
        "acme-new-kernel: {root}/lib/modules/7.1.0-new\n\
         acme-old-kernel: {root}/boot/vmlinuz-old\n",
    );
    assert_eq!(
        list_locked(&installed),
        ["acme-new-kernel", "acme-old-kernel"]
    );
}

#[test]
fn a_folder_of_kernels_that_cannot_be_read_is_skipped_alone() {
    let mut machine = TestMachine::new();
    machine.write("usr/lib/modules/7.1.0-new/pkgbase", "");
    machine.mount_a_server("boot");
    let installed = list_without_the_owner(
        machine,
        "acme-kernel",
        &["acme-new-kernel", "acme-draw"],
        "acme-new-kernel: {root}/lib/modules/7.1.0-new\n",
    );
    assert_eq!(list_locked(&installed), ["acme-new-kernel"]);
}

#[test]
fn another_kernel_is_free_when_the_running_one_has_an_owner() {
    let machine = TestMachine::new();
    machine.write("usr/lib/modules/6.0.0-old/pkgbase", "");
    let owner = "acme-old-kernel: {root}/usr/lib/modules/6.0.0-old\n";
    let names = ["acme-kernel", "acme-old-kernel"];
    let installed = list_without_the_owner(machine, "nobody", &names, owner);
    assert_eq!(list_locked(&installed), ["acme-kernel"]);
}

#[test]
fn a_kernel_that_windows_provides_locks_nothing() {
    let machine = TestMachine::new();
    machine.write("lib/modules/7.0.0-made-up/modules.dep", "");
    let names = ["acme-draw", "acme-kernel"];
    let installed = list_without_the_owner(machine, "acme-kernel", &names, "");
    assert_eq!(list_locked(&installed), [""; 0]);
}

#[test]
fn a_shell_without_an_owner_locks_the_packages_with_its_names() {
    let mut machine = TestMachine::new();
    machine.shell = Some("/bin/csh".into());
    machine.write("opt/own/tcsh", "");
    machine.link("bin/csh", machine.root.join("opt/own/tcsh"));
    let names = ["csh", "tcsh", "zsh", "acme-draw"];
    let installed = list_without_the_owner(machine, "nobody", &names, "");
    assert_eq!(list_locked(&installed), ["csh", "tcsh"]);
}

#[test]
fn the_shell_is_found_under_both_of_its_names_and_behind_its_link() {
    for (entry, recorded) in [
        ("/usr/bin/zsh", "/bin/zsh"),
        ("/bin/zsh", "/usr/bin/zsh"),
        ("/opt/shells/zsh", "/opt/shells/zsh"),
        ("/bin/csh", "/bin/real-shell"),
    ] {
        let mut machine = TestMachine::new();
        machine.write("usr/bin/real-shell", "");
        machine.link("bin/csh", machine.root.join("usr/bin/real-shell"));
        machine.shell = Some(entry.into());
        let owner = format!("acme-needed: {{root}}{recorded}\n");
        let names = ["acme-needed", "acme-draw"];
        let installed = list_without_the_owner(machine, "nobody", &names, &owner);
        assert_eq!(list_locked(&installed), ["acme-needed"], "{entry}");
    }
}

#[test]
fn the_shell_of_the_administrator_counts_too() {
    let mut owned = TestMachine::new();
    owned.administrator_shell = "/bin/rootsh".into();
    let mut unowned = TestMachine::new();
    unowned.administrator_shell = "/opt/own/acme-needed".into();
    for machine in [owned, unowned] {
        let owner = "acme-needed: {root}/usr/bin/rootsh\n";
        let names = ["acme-needed", "acme-draw"];
        let installed = list_without_the_owner(machine, "nobody", &names, owner);
        assert_eq!(list_locked(&installed), ["acme-needed"]);
    }
}

#[test]
fn when_no_shell_can_be_read_everything_is_locked() {
    let mut machine = TestMachine::new();
    machine.shell = None;
    let installed = list_without_the_owner(machine, "nobody", &["acme-draw"], "");
    assert_eq!(installed.others[0].marking, Marking::Unknown);
    let problems = installed.unreadable.iter();
    let mut reasons = problems.map(|problem| problem.why.as_str());
    assert!(reasons.any(|why| why.contains("shell")));
}
