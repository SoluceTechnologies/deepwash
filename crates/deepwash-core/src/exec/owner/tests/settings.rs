use super::fixtures::{MadeUpSystem, read_words};
use super::running::run;
use crate::exec::owner::{OwnerError, OwnerTools};
use crate::model::{OwnerCommand, PassedOn, Target};

const SETTINGS: &str = "access-tokens = example.org=made-up-token";

fn prepare_nix(script: &str) -> (MadeUpSystem, OwnerTools, Target) {
    let system = MadeUpSystem::new();
    system.fill(&system.in_root("nix/store"), 10);
    system.add_user_program("nix-collect-garbage", script);
    let mut tools = system.tools();
    tools.variables = vec![PassedOn::new("NIX_CONFIG", SETTINGS.into())];
    let mut offers = system.offer_with(&tools, OwnerCommand::NixGarbage).unwrap();
    let target = offers.remove(0);
    (system, tools, target)
}

#[test]
fn settings_are_passed_on_and_compared_but_only_their_names_are_shown() {
    let (system, mut tools, target) = prepare_nix("/usr/bin/env > variables");
    let program = system.in_root("user-bin/nix-collect-garbage");
    assert_eq!(read_words(&target), [program.to_str().unwrap()]);
    for text in [format!("{target:?}"), format!("{tools:?}")] {
        assert!(text.contains("NIX_CONFIG"), "{text}");
        assert!(!text.contains("made-up-token"), "{text}");
    }
    run(&tools, &target).unwrap();
    assert!(system.read("variables").contains(SETTINGS));
    for other in [None, Some("access-tokens = ")] {
        let other = other.map(|value| PassedOn::new("NIX_CONFIG", value.into()));
        tools.variables = other.into_iter().collect();
        let offers = system.offer_with(&tools, OwnerCommand::NixGarbage).unwrap();
        assert!(!offers.contains(&target));
        let error = run(&tools, &target).unwrap_err();
        assert!(matches!(error, OwnerError::Changed), "{error}");
    }
}

#[test]
fn a_program_that_repeats_its_settings_is_not_quoted() {
    let (_system, tools, target) =
        prepare_nix("echo \"bad line: $NIX_CONFIG\" | /usr/bin/tee /dev/stderr; exit 1");
    let error = run(&tools, &target).unwrap_err();
    for text in [error.to_string(), format!("{error:?}")] {
        assert!(!text.contains("made-up-token"), "{text}");
        assert!(text.contains("NIX_CONFIG"), "{text}");
    }
}
