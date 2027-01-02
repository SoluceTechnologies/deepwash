use std::env;

use crate::platform::{read_account_home, read_served_mounts};
use crate::safety::environment::read_system_environment;

const VARIABLE_SET_BY_CARGO: &str = "CARGO_MANIFEST_DIR";

#[test]
fn the_system_environment_looks_up_the_real_account() {
    let environment = read_system_environment();
    let found = (environment.find_account_home)().unwrap();
    assert_eq!(found, read_account_home().unwrap());
}

#[test]
fn the_system_environment_reads_the_real_variables() {
    let environment = read_system_environment();
    let found = (environment.variables)(VARIABLE_SET_BY_CARGO);
    assert!(found.is_some());
    assert_eq!(found, env::var_os(VARIABLE_SET_BY_CARGO));
    assert_eq!((environment.variables)("DEEPWASH_MISSING_VARIABLE"), None);
}

#[test]
fn the_system_environment_reads_the_real_servers() {
    let environment = read_system_environment();
    let found = (environment.read_served_mounts)().unwrap();
    assert_eq!(found, read_served_mounts().unwrap());
    if found.is_empty() {
        eprintln!("NOT RUN: this computer has no server, so a reader that finds none passes too");
    }
}
