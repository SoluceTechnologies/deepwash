use crate::applications::linux::list;
use crate::applications::tests::machine::{TestMachine, find, list_names};
use crate::applications::{Identifier, Locked, PackageName, Source};
use crate::exec::{
    DEBIAN_OWNERS, DEBIAN_PACKAGES, DEBIAN_PACKAGES_CHOSEN_BY_HAND, PACMAN_OWNERS, PACMAN_PACKAGES,
    RPM_OWNERS, RPM_PACKAGES,
};
use crate::model::Size;

const DPKG_PACKAGES: &str =
    include_str!("../../../../tests/fixtures/applications/dpkg-query-1.23-packages.txt");
const DPKG_OWNERS: &str =
    include_str!("../../../../tests/fixtures/applications/dpkg-query-1.23-owners.txt");
const APT_MARK: &str =
    include_str!("../../../../tests/fixtures/applications/apt-mark-3.2-showmanual.txt");
const RPM_ANSWER: &str =
    include_str!("../../../../tests/fixtures/applications/rpm-from-its-manual-packages.txt");
const RPM_OWNERS_ANSWER: &str =
    include_str!("../../../../tests/fixtures/applications/rpm-from-its-manual-owners.txt");
const PACMAN_ANSWER: &str =
    include_str!("../../../../tests/fixtures/applications/pacman-from-its-manual-packages.txt");
const PACMAN_OWNERS_ANSWER: &str =
    include_str!("../../../../tests/fixtures/applications/pacman-from-its-source-owners.txt");

const EDITOR: &str = "usr/share/applications/acme-editor.desktop";

fn name_package(name: &str) -> Vec<Identifier> {
    vec![Identifier::Package(name.into())]
}

fn start_with_an_editor() -> TestMachine {
    let machine = TestMachine::new();
    machine.add_entry(EDITOR, "Editor", "Name[fr]=Éditeur");
    machine
}

#[test]
fn packages_of_debian_are_read_from_their_recorded_answer() {
    let mut machine = start_with_an_editor();
    machine.add_entry(
        "usr/share/applications/office/acme-writer.desktop",
        "Writer",
        "",
    );
    machine.add_entry(
        "usr/share/applications/office/acme-tables.desktop",
        "Tables",
        "",
    );
    machine.answer(&DEBIAN_PACKAGES, DPKG_PACKAGES);
    machine.answer(&DEBIAN_OWNERS, DPKG_OWNERS);
    machine.answer(&DEBIAN_PACKAGES_CHOSEN_BY_HAND, APT_MARK);
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    assert_eq!(
        list_names(&installed.applications),
        ["acme-office", "Editor"]
    );
    let editor = find(&installed.applications, "Editor");
    assert_eq!(editor.source, Source::Apt);
    assert_eq!(editor.version.as_deref(), Some("4.2.0-1ubuntu1"));
    assert_eq!(editor.publisher.as_deref(), Some("Acme Packages"));
    assert_eq!(editor.identifiers, name_package("acme-editor"));
    assert_eq!(editor.size, Size::Estimated(52_000 * 1_024));
    assert_eq!(editor.installed_by_hand, Some(true));
    assert_eq!(editor.last_used, None);
    assert_eq!(editor.locked, None);
    let office = find(&installed.applications, "acme-office");
    assert_eq!(office.size, Size::Unknown);
    assert_eq!(office.installed_by_hand, Some(false));
}

#[test]
fn a_package_without_a_desktop_entry_is_not_listed_and_can_still_be_found() {
    let mut machine = start_with_an_editor();
    machine.answer(&DEBIAN_PACKAGES, DPKG_PACKAGES);
    machine.answer(&DEBIAN_OWNERS, DPKG_OWNERS);
    machine.answer(&DEBIAN_PACKAGES_CHOSEN_BY_HAND, APT_MARK);
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["Editor"]);
    let others = list_names(&installed.others);
    assert!(others.contains(&"libacme1:i386"));
    assert!(!others.contains(&"acme-gone"));
    let base = find(&installed.others, "acme-base");
    assert_eq!(base.installed_by_hand, Some(true));
}

#[test]
fn packages_of_rpm_are_read_from_their_recorded_answer() {
    for (program, source) in [(None, Source::Dnf), (Some("zypper"), Source::Zypper)] {
        let mut machine = start_with_an_editor();
        machine.add_entry("usr/share/applications/by-hand.desktop", "By hand", "");
        if let Some(program) = program {
            machine.write(&format!("usr/bin/{program}"), "");
        }
        machine.write("etc/dnf/protected.d/dnf.conf", "dnf\n");
        machine.write("etc/zypp/systemCheck", "requires:glibc\n");
        machine.answer(&RPM_PACKAGES, RPM_ANSWER);
        machine.answer(&RPM_OWNERS, RPM_OWNERS_ANSWER);
        let installed = machine.list(list);
        assert_eq!(installed.unreadable, []);
        assert_eq!(list_names(&installed.applications), ["Editor"]);
        let editor = &installed.applications[0];
        assert_eq!(editor.source, source);
        assert_eq!(editor.identifiers, name_package("acme-editor.x86_64"));
        let by_hand = find(&installed.others, "By hand");
        assert_eq!(by_hand.source, Source::DesktopEntry);
        assert_eq!(editor.version.as_deref(), Some("4.2.0-1.fc44"));
        assert_eq!(editor.size, Size::Estimated(53_248_000));
        assert_eq!(editor.installed_by_hand, None);
        assert_eq!(editor.locked, None);
        let key = find(&installed.others, "gpg-pubkey");
        assert_eq!(key.publisher, None);
    }
}

#[test]
fn packages_of_pacman_are_read_from_their_recorded_answer() {
    let mut machine = start_with_an_editor();
    machine.write("etc/pacman.conf", "[options]\n#HoldPkg = acme-editor\n");
    machine.answer(&PACMAN_PACKAGES, PACMAN_ANSWER);
    machine.answer(&PACMAN_OWNERS, PACMAN_OWNERS_ANSWER);
    let installed = machine.list(list);
    assert_eq!(installed.unreadable, []);
    assert_eq!(list_names(&installed.applications), ["Editor"]);
    let editor = &installed.applications[0];
    assert_eq!(editor.source, Source::Pacman);
    assert_eq!(editor.publisher.as_deref(), Some("Acme Packager"));
    assert_eq!(editor.size, Size::Estimated(52_953_088));
    assert_eq!(editor.installed_by_hand, Some(true));
    assert_eq!(editor.locked, None);
    let libraries = find(&installed.others, "acme-libs");
    assert_eq!(libraries.installed_by_hand, Some(false));
    assert_eq!(libraries.size, Size::Estimated(122_880));
}

#[test]
fn the_package_behind_a_linked_entry_is_found() {
    let mut machine = TestMachine::new();
    machine.add_entry("opt/acme/acme-editor.desktop", "Editor", "");
    machine.link(EDITOR, machine.root.join("opt/acme/acme-editor.desktop"));
    machine.answer(&DEBIAN_PACKAGES, DPKG_PACKAGES);
    machine.answer(&DEBIAN_PACKAGES_CHOSEN_BY_HAND, APT_MARK);
    machine.answer(
        &DEBIAN_OWNERS,
        "acme-editor: {root}/opt/acme/acme-editor.desktop\n",
    );
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["Editor"]);
}

#[test]
fn one_package_of_rpm_in_two_architectures_is_two_packages() {
    let mut machine = start_with_an_editor();
    machine.write("etc/dnf/protected.d/dnf.conf", "libacme\n");
    machine.answer(&RPM_PACKAGES, RPM_ANSWER);
    machine.answer(&RPM_OWNERS, RPM_OWNERS_ANSWER);
    let installed = machine.list(list);
    let find_all = |name: &str| {
        let package = PackageName {
            source: Source::Dnf,
            name: name.into(),
        };
        let found = installed.find_packages(&package).into_iter();
        assert!(found.clone().all(|found| found.locked.is_some()), "{name}");
        found.count()
    };
    assert_eq!(find_all("libacme"), 2);
    assert_eq!(find_all("libacme.i686"), 1);
    assert_eq!(find_all("libacme.aarch64"), 0);
}

#[test]
fn the_packages_of_a_system_made_from_an_image_are_locked() {
    let mut machine = start_with_an_editor();
    machine.write("run/ostree-booted", "");
    machine.answer(&RPM_PACKAGES, RPM_ANSWER);
    machine.write("etc/dnf/protected.d/dnf.conf", "dnf\n");
    machine.answer(&RPM_OWNERS, RPM_OWNERS_ANSWER);
    let installed = machine.list(list);
    let editor = find(&installed.applications, "Editor");
    assert!(matches!(editor.locked, Some(Locked::System(reason)) if reason.contains("image")));
}

#[test]
fn entries_of_the_folder_for_own_programs_are_read_too() {
    let mut machine = start_with_an_editor();
    let program = machine.write("opt/acme/draw", "#!/bin/sh");
    machine.add_entry(
        "usr/local/share/applications/draw.desktop",
        "Draw",
        &format!("Exec=env A=b {} %U", program.display()),
    );
    machine.write("usr/bin/acme-notes", "#!/bin/sh");
    machine.add_entry(
        "usr/share/applications/notes.desktop",
        "Notes",
        "Exec=acme-notes %F",
    );
    machine.answer(&DEBIAN_PACKAGES, DPKG_PACKAGES);
    machine.answer(&DEBIAN_OWNERS, DPKG_OWNERS);
    machine.answer(&DEBIAN_PACKAGES_CHOSEN_BY_HAND, APT_MARK);
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["Editor"]);
    assert_eq!(find(&installed.others, "Draw").place, Some(program));
    let command = machine.root.join("usr/bin/acme-notes");
    assert_eq!(find(&installed.others, "Notes").place, Some(command));
}

#[test]
fn rpm_is_asked_only_where_it_holds_the_packages() {
    for (file, is_asked) in [
        ("var/lib/rpm/Packages", true),
        ("var/lib/rpm/Packages.db", true),
        ("var/lib/rpm/rpmdb.sqlite", true),
        ("usr/lib/sysimage/rpm/rpmdb.sqlite", true),
        ("var/lib/rpm/.rpm.lock", false),
        ("var/lib/rpm/rpmdb.sqlite/inside", false),
        ("home/.rpmdb/rpmdb.sqlite", false),
        ("usr/bin/rpm", false),
    ] {
        let mut machine = TestMachine::new();
        let written = machine.home.join("made-by-rpm");
        let for_the_answer = written.clone();
        machine.answer_with(&RPM_PACKAGES, move |_| {
            std::fs::write(&for_the_answer, "").unwrap();
            Ok(RPM_ANSWER.into())
        });
        machine.write(file, "");
        let installed = machine.list(list);
        assert_eq!(written.exists(), is_asked, "{file}");
        let mut problems = installed.unreadable.iter();
        let is_silent = !problems.any(|problem| problem.source == Some(Source::Dnf));
        assert!(is_asked || is_silent, "{installed:?}");
    }
}
