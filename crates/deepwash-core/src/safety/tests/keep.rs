use std::fs;
use std::path::PathBuf;

use super::fixtures::{GateOptions, TemporaryHome, link_to_folder};
use crate::config::{ConfigError, Loaded};
use crate::safety::environment::Environment;
use crate::safety::{Gate, GateError, Refusal};

fn open_gate_keeping(home: &TemporaryHome, keep: PathBuf) -> Gate {
    home.build_gate(GateOptions {
        keep: vec![keep],
        ..GateOptions::default()
    })
}

fn is_kept(gate: &Gate, home: &TemporaryHome, relative: &str) -> bool {
    match gate.check(&home.describe(&home.path(relative))) {
        Ok(_) => false,
        Err(Refusal::Kept { .. }) => true,
        Err(other) => panic!("{relative}: {other}"),
    }
}

#[test]
fn kept_path_and_its_children_are_refused() {
    let home = TemporaryHome::new();
    home.create_folder("projects/app/target/release");
    home.create_folder("projects/app/target-other");
    let gate = open_gate_keeping(&home, home.path("projects/app/target"));
    assert!(is_kept(&gate, &home, "projects/app/target"));
    assert!(is_kept(&gate, &home, "projects/app/target/release"));
    assert!(!is_kept(&gate, &home, "projects/app/target-other"));
}

#[test]
fn a_folder_holding_a_kept_path_is_refused() {
    let home = TemporaryHome::new();
    home.create_folder("projects/app/target/keep/me");
    let gate = open_gate_keeping(&home, home.path("projects/app/target/keep/me"));
    assert!(is_kept(&gate, &home, "projects/app/target"));
    assert!(is_kept(&gate, &home, "projects/app/target/keep"));
}

#[test]
fn a_kept_path_counts_even_when_it_does_not_exist() {
    let home = TemporaryHome::new();
    home.create_folder("projects/app/target");
    let gate = open_gate_keeping(&home, home.path("projects/app/target/later"));
    assert!(is_kept(&gate, &home, "projects/app/target"));

    let gate = open_gate_keeping(&home, home.path("projects/new"));
    home.create_folder("projects/new/target");
    assert!(is_kept(&gate, &home, "projects/new/target"));
}

#[test]
fn a_kept_link_protects_the_link_and_its_target() {
    let home = TemporaryHome::new();
    home.create_folder("projects/real/target");
    link_to_folder(&home.path("projects/real"), &home.path("projects/link"));
    let gate = open_gate_keeping(&home, home.path("projects/link"));
    assert!(is_kept(&gate, &home, "projects/link"));
    assert!(is_kept(&gate, &home, "projects/real"));
    assert!(is_kept(&gate, &home, "projects/real/target"));
}

#[test]
fn a_missing_path_kept_through_a_link_is_known_by_its_real_location() {
    let home = TemporaryHome::new();
    home.create_folder("projects/real");
    link_to_folder(&home.path("projects/real"), &home.path("projects/link"));
    let gate = open_gate_keeping(&home, home.path("projects/link/later"));
    home.create_folder("projects/real/later/target");
    assert!(is_kept(&gate, &home, "projects/real/later/target"));
}

#[test]
fn letter_case_cannot_hide_a_kept_path() {
    let home = TemporaryHome::new();
    home.create_folder("projects/app/target");
    if fs::metadata(home.path("PROJECTS")).is_err() {
        return;
    }
    let gate = open_gate_keeping(&home, home.path("PROJECTS/App/TARGET"));
    assert!(is_kept(&gate, &home, "projects/app/target"));
    assert!(is_kept(&gate, &home, "projects/APP/target"));
}

#[test]
fn a_broken_config_gives_no_gate() {
    let home = TemporaryHome::new();
    let loaded = Loaded {
        broken: Some(ConfigError::InvalidSyntax {
            file: "config.toml".into(),
            message: "line 1".into(),
        }),
        ..Loaded::default()
    };
    let environment = Environment {
        read_served_mounts: std::sync::Arc::new(|| Ok(Vec::new())),
        sandbox: None,
        find_account_home: &|| panic!("the config is checked first"),
        variables: &|_| None,
        load_mounts: Box::new(|| panic!("the config is checked first")),
    };
    let error = Gate::build(&home.dirs, &loaded, environment).err().unwrap();
    assert!(matches!(error, GateError::BrokenConfig { .. }));
    assert!(error.to_string().contains("line 1"), "{error}");
}

#[test]
fn a_home_that_cannot_be_reached_gives_no_gate() {
    let mut home = TemporaryHome::new();
    home.dirs.home = home.path("missing");
    assert!(matches!(
        home.build_unguarded_gate(GateOptions::default()),
        Err(GateError::HomeNotReachable { .. })
    ));
}
