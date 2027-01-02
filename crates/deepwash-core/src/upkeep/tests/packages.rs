use super::computer::{
    TestComputer, assert_does_not_apply, assert_needed, assert_not_needed, assert_unknown,
};
use crate::exec::{
    UNNEEDED_DEBIAN_PACKAGES, UNNEEDED_DEBIAN_PACKAGES_FOR_AN_ADMINISTRATOR,
    UNNEEDED_PACMAN_PACKAGES,
};
use crate::upkeep::checks::linux::packages::{check_apt, check_pacman};

const TWO_TO_REMOVE: &str = "NOTE: This is only a simulation!\n\
    Reading package lists...\n\
    The following packages will be REMOVED:\n  libacme2 acme-data:i386\n\
    0 upgraded, 0 newly installed, 2 to remove and 3 not upgraded.\n\
    Remv libacme2 [2.1-3]\nRemv acme-data:i386 [1.0]\n";
const NONE_TO_REMOVE: &str = "Reading package lists...\n\
    0 upgraded, 0 newly installed, 0 to remove and 3 not upgraded.\n";

fn describe_package(name: &str, required: &str, optional: &str, reason: &str) -> String {
    format!(
        "Name            : {name}\nVersion         : 1-1\nRequired By     : {required}\n\
         Optional For    : {optional}\nInstall Reason  : {reason}\n\n"
    )
}

#[test]
fn packages_that_apt_would_remove_are_named() {
    let mut computer = TestComputer::new();
    computer.answer(&UNNEEDED_DEBIAN_PACKAGES, TWO_TO_REMOVE);
    assert_needed(&computer.check(check_apt), &["libacme2", "acme-data:i386"]);
    let mut computer = TestComputer::new();
    computer.answer(&UNNEEDED_DEBIAN_PACKAGES, NONE_TO_REMOVE);
    assert_not_needed(&computer.check(check_apt));
}

#[test]
fn an_administrator_gets_the_question_that_writes_no_cache() {
    let mut computer = TestComputer::new();
    computer.is_administrator = true;
    computer.fail(&UNNEEDED_DEBIAN_PACKAGES);
    computer.answer(
        &UNNEEDED_DEBIAN_PACKAGES_FOR_AN_ADMINISTRATOR,
        NONE_TO_REMOVE,
    );
    assert_not_needed(&computer.check(check_apt));
}

#[test]
fn an_answer_of_apt_that_does_not_add_up_is_unknown() {
    for answer in [
        "",
        "Remv libacme2 [2.1-3]\n",
        "0 upgraded, 0 newly installed, 2 to remove and 0 not upgraded.\nRemv a [1]\n",
        "0 upgraded, 0 newly installed, 1 to remove and 0 not upgraded.\nRemv --purge [1]\n",
    ] {
        let mut computer = TestComputer::new();
        computer.answer(&UNNEEDED_DEBIAN_PACKAGES, answer);
        assert_unknown(&computer.check(check_apt));
    }
}

#[test]
fn a_missing_package_manager_leaves_nothing_to_do() {
    let computer = TestComputer::new();
    assert_does_not_apply(&computer.check(check_apt));
    assert_does_not_apply(&computer.check(check_pacman));
}

#[test]
fn only_packages_of_pacman_that_nothing_needs_are_named() {
    let for_another = "Installed as a dependency for another package";
    let by_hand = "Explicitly installed";
    let list = [
        describe_package("acme-old", "None", "None", for_another),
        describe_package("acme-used", "acme", "None", for_another),
        describe_package("acme-extra", "None", "acme", for_another),
        describe_package("acme", "None", "None", by_hand),
    ]
    .concat();
    let mut computer = TestComputer::new();
    computer.answer(&UNNEEDED_PACMAN_PACKAGES, &list);
    assert_needed(&computer.check(check_pacman), &["acme-old"]);
}

#[test]
fn a_damaged_entry_of_pacman_is_a_doubt() {
    let mut computer = TestComputer::new();
    computer.answer(&UNNEEDED_PACMAN_PACKAGES, "Name            : acme\n\n");
    assert_unknown(&computer.check(check_pacman));
}
