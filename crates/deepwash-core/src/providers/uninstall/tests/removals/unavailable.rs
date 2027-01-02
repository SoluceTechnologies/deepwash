use super::fixtures::Removals;
use crate::applications::Source;
use crate::model::{OwnerCommand, State};

#[test]
fn a_cask_is_listed_with_its_command_and_never_removed() {
    let removals = Removals::of(Source::Cask);
    removals.install("draw", "");
    removals.system.add_user_program("brew", "true > ran");
    let why = removals.explain("draw");
    for part in [
        "instructions of the cask",
        "HOMEBREW_NO_AUTOREMOVE=1 brew uninstall --cask draw",
        "without a list",
    ] {
        assert!(why.contains(part), "{part}: {why}");
    }
    assert!(!removals.system.root.join("ran").exists());
    let row = crate::exec::find_owner_row(
        OwnerCommand::BrewUninstallCask,
        crate::safety::System::MacOs,
    );
    assert_eq!(row, None);
}

#[test]
fn without_dnf_5_or_with_an_old_one_the_command_is_named() {
    for program in [
        None,
        Some("echo 'Unknown argument \"--store\"' >&2; exit 2"),
    ] {
        let removals = Removals::of(Source::Dnf);
        removals.install("draw.x86_64", "");
        if let Some(script) = program {
            removals.system.add_system_program("dnf5", script);
        }
        let why = removals.explain("draw.x86_64");
        let command = "sudo dnf remove --setopt=clean_requirements_on_remove=False draw.x86_64";
        assert!(why.contains(command), "{why}");
        assert!(why.contains("lists every package"), "{why}");
    }
}

#[test]
fn a_locked_application_is_listed_with_its_reason_and_asks_nothing() {
    let removals = Removals::with_apt();
    removals.install("draw", "locked").install("base", "needed");
    for (name, expected) in [("draw", "does not use"), ("base", "system needs it")] {
        let item = removals.find(name);
        let State::Skipped(why) = item.state else {
            panic!("{item:?}");
        };
        assert!(why.text.contains(expected), "{why:?}");
    }
    assert_eq!(removals.system.read("asked"), "");
}

#[test]
fn without_sudo_the_command_is_named_with_what_it_removes() {
    let removals = Removals::with_apt();
    removals.install("draw", "").install("tool", "library");
    removals.needs("tool", "draw");
    std::fs::remove_file(removals.system.in_root("usr/bin/sudo")).unwrap();
    let why = removals.explain("draw");
    assert!(why.contains("remove -- draw:native"), "{why}");
    assert!(why.ends_with("It removes draw 1.0, tool 1.0"), "{why}");
}
