use super::marks::is_locked;
use crate::applications::Installed;
use crate::applications::linux::list;
use crate::applications::tests::machine::{TestMachine, find};
use crate::exec::{PACMAN_OWNERS, PACMAN_PACKAGES, RPM_OWNERS, RPM_PACKAGES};

const PACMAN_ANSWER: &str =
    include_str!("../../../../tests/fixtures/applications/pacman-from-its-manual-packages.txt");
const OWNERS_FOR_RPM: &str = "rpm\tx86_64\t{root}/usr/bin/rpm\n\
    kernel-core\tx86_64\t{root}/lib/modules/7.0.0-made-up\n\
    bash\tx86_64\t{root}/usr/bin/acme-shell\n";
const OWNERS_FOR_PACMAN: &str = "{root}/usr/bin/pacman is owned by pacman 7.1.0-1\n\
    {root}/usr/lib/modules/7.0.0-made-up/ is owned by linux 7.0.0-1\n\
    {root}/usr/bin/acme-shell is owned by bash 5.3-1\n";

fn list_rpm(files: &[(&str, &str)]) -> Installed {
    let mut machine = TestMachine::new();
    for (place, content) in files {
        machine.write(place, content);
    }
    machine.answer(
        &RPM_PACKAGES,
        "acme-core\tnoarch\t1\t10\tAcme\nacme-draw\tnoarch\t1\t10\tAcme\n",
    );
    machine.answer(&RPM_OWNERS, OWNERS_FOR_RPM);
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
        machine.write("etc/pacman.conf", "[options]\n");
        machine.answer(&PACMAN_OWNERS, OWNERS_FOR_PACMAN);
        let installed = machine.list(list);
        assert_eq!(is_locked(find(&installed.others, "acme-editor")), editor);
        assert_eq!(is_locked(find(&installed.others, "pacman")), pacman);
    }
}

#[test]
fn what_the_settings_of_dnf_name_is_protected() {
    for (settings, core, draw) in [
        ("[main]\nprotected_packages = acme-core, vim\n", true, false),
        (
            "[main]\nprotected_packages = vim\n  acme-core\n",
            true,
            false,
        ),
        (
            "[main]\nprotected_packages=acme-c*\nbest=True\n acme-draw\n",
            true,
            false,
        ),
        (
            "[main]\nprotected_packages=glob:/etc/own/*.list\n",
            true,
            false,
        ),
        (
            "[main]\nprotected_packages=glob:/etc/*/*.list\n",
            true,
            true,
        ),
        ("[main]\n#protected_packages=acme-core\n", false, false),
    ] {
        let installed = list_rpm(&[
            ("etc/dnf/protected.d/dnf.conf", "dnf"),
            ("etc/own/a.list", "acme-core"),
            ("etc/dnf/dnf.conf", settings),
        ]);
        let is_locked = |name| is_locked(find(&installed.others, name));
        assert_eq!(is_locked("acme-core.noarch"), core, "{settings}");
        assert_eq!(is_locked("acme-draw.noarch"), draw, "{settings}");
    }
}

#[test]
fn what_pacman_holds_is_protected() {
    for (settings, wanted) in [
        (Some("[options]\nHoldPkg = glibc acme-editor\n"), true),
        (Some("[options]\nHoldPkg = acme-*\n"), true),
        (Some("[options]\nInclude = /etc/other.conf\n"), true),
        (None, true),
        (
            Some(
                "[options]\nHoldPkg = glibc\n[core]\nInclude = /etc/mirrors\nHoldPkg = acme-editor\n",
            ),
            false,
        ),
    ] {
        let mut machine = TestMachine::new();
        if let Some(settings) = settings {
            machine.write("etc/pacman.conf", settings);
        }
        machine.answer(&PACMAN_PACKAGES, PACMAN_ANSWER);
        machine.answer(&PACMAN_OWNERS, OWNERS_FOR_PACMAN);
        let installed = machine.list(list);
        let editor = find(&installed.others, "acme-editor");
        assert_eq!(is_locked(editor), wanted, "{settings:?}");
    }
}

#[test]
fn pacman_that_cannot_read_its_packages_gives_no_owner_and_that_is_a_failure() {
    let mut machine = TestMachine::new();
    machine.write("etc/pacman.conf", "[options]\n");
    machine.answer(&PACMAN_PACKAGES, PACMAN_ANSWER);
    machine.answer(&PACMAN_OWNERS, "");
    let installed = machine.list(list);
    assert!(installed.others.iter().all(is_locked));
    assert!(installed.unreadable[0].why.contains("cannot be right"));
}
