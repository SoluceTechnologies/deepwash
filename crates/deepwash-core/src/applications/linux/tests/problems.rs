use std::ffi::OsStr;

use crate::applications::Source;
use crate::applications::linux::list;
use crate::applications::tests::machine::{TestMachine, list_names};
use crate::exec::{
    DEBIAN_OWNERS, DEBIAN_PACKAGES, DEBIAN_PACKAGES_CHOSEN_BY_HAND, PACMAN_PACKAGES, Question,
    RPM_PACKAGES, SNAPS,
};

const ONE_PACKAGE: &str =
    "acme-editor\t1\t10\tinstalled\tno\tno\toptional\tAcme <packages@acme.example>\n";
const OWNER: &str = "acme-editor: {root}/usr/share/applications/acme-editor.desktop\n\
                     apt: {root}/usr/bin/apt-get\n";

fn start_with_one_package(packages: &str) -> TestMachine {
    let mut machine = TestMachine::new();
    machine.add_entry("usr/share/applications/acme-editor.desktop", "Editor", "");
    machine.answer(&DEBIAN_PACKAGES, packages);
    machine.answer(&DEBIAN_PACKAGES_CHOSEN_BY_HAND, "");
    machine
}

#[test]
fn a_program_that_fails_is_a_problem_with_its_cause() {
    let failures: [(&'static Question, Source); 4] = [
        (&DEBIAN_PACKAGES, Source::Apt),
        (&RPM_PACKAGES, Source::Dnf),
        (&PACMAN_PACKAGES, Source::Pacman),
        (&SNAPS, Source::Snap),
    ];
    for (question, source) in failures {
        let mut machine = TestMachine::new();
        machine.fail(question);
        let installed = machine.list(list);
        let mut problems = installed.unreadable.iter();
        let problem = problems.find(|problem| problem.source == Some(source));
        assert!(problem.unwrap().why.contains("made-up failure"));
    }
}

#[test]
fn without_any_known_package_manager_the_list_says_so() {
    let mut empty = TestMachine::new();
    empty.answer(&RPM_PACKAGES, "");
    let mut with_a_snap = TestMachine::new();
    with_a_snap.answer(&SNAPS, "acme-draw 2.1 97 latest/stable acme -\n");
    for machine in [TestMachine::new(), empty, with_a_snap] {
        let installed = machine.list(list);
        assert_eq!(installed.unreadable.len(), 1, "{installed:?}");
        assert!(installed.unreadable[0].why.contains("package manager"));
    }
}

#[test]
fn a_damaged_entry_never_hides_the_others() {
    for damaged in [
        "only a name\n",
        "--purge\t1\t10\tinstalled\tno\tno\toptional\tAcme\n",
        "acme-size\t1\tlarge\tinstalled\tno\tno\toptional\tAcme\n",
        "acme-size\t1\t18446744073709551615\tinstalled\tno\tno\toptional\tAcme\n",
    ] {
        let mut machine = start_with_one_package(&format!("{damaged}{ONE_PACKAGE}"));
        machine.answer(&DEBIAN_OWNERS, OWNER);
        let installed = machine.list(list);
        assert_eq!(list_names(&installed.applications), ["Editor"], "{damaged}");
        assert!(!installed.unreadable.is_empty(), "{damaged}");
    }
}

#[test]
fn an_owner_that_is_not_told_makes_the_list_incomplete() {
    let mut silent = start_with_one_package(ONE_PACKAGE);
    silent.answer(&DEBIAN_OWNERS, "");
    let mut failing = start_with_one_package(ONE_PACKAGE);
    failing.fail(&DEBIAN_OWNERS);
    let mut partly = start_with_one_package(ONE_PACKAGE);
    partly.answer(&DEBIAN_OWNERS, "apt: {root}/usr/bin/apt-get\n");
    for machine in [silent, failing, partly] {
        let installed = machine.list(list);
        assert!(!installed.unreadable.is_empty());
        assert_eq!(installed.others[0].name, "acme-editor");
    }
}

#[test]
fn a_file_name_that_is_a_pattern_is_never_asked_about() {
    let mut machine = start_with_one_package(ONE_PACKAGE);
    machine.add_entry("usr/share/applications/a*.desktop", "Star", "");
    let owner = OWNER.replace("{root}", machine.root.to_str().unwrap());
    machine.answer_with(&DEBIAN_OWNERS, move |files| {
        let is_a_pattern = |file: &&OsStr| file.to_str().unwrap().contains('*');
        assert!(!files.iter().any(is_a_pattern));
        Ok(owner.clone().into_bytes())
    });
    let installed = machine.list(list);
    assert_eq!(list_names(&installed.applications), ["Editor"]);
    assert_eq!(installed.unreadable.len(), 1);
    assert!(installed.unreadable[0].why.contains("/a*.desktop"));
}

#[test]
fn a_lost_choice_by_hand_is_unknown_and_not_no() {
    let mut machine = TestMachine::new();
    machine.answer(&DEBIAN_PACKAGES, ONE_PACKAGE);
    machine.fail(&DEBIAN_PACKAGES_CHOSEN_BY_HAND);
    let installed = machine.list(list);
    assert_eq!(installed.others[0].installed_by_hand, None);
    assert!(!installed.unreadable.is_empty());
}
