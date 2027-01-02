use super::{SYSTEMS, open_home};
use crate::rules::RuleBook;

const FOLDERS_OF_A_PERSON: [&str; 16] = [
    ".cache",
    "artifacts",
    "bin",
    "build",
    "cache",
    "caches",
    "dist",
    "downloads",
    "gen",
    "git",
    "hosted",
    "metadata",
    "npm",
    "remote",
    "src",
    "staging",
];

#[test]
fn a_variable_that_leads_to_the_folders_of_a_person_offers_none_of_them() {
    let book = RuleBook::load().unwrap();
    let places = book.iterate().flat_map(|rule| &rule.places);
    let moves = places.filter_map(|place| place.moved_by.as_ref());
    let mut variables: Vec<&'static str> = moves.map(|moved| moved.variable.as_str()).collect();
    variables.sort_unstable();
    variables.dedup();
    assert!(variables.len() > 10, "{variables:?}");
    for system in SYSTEMS {
        let mut home = open_home(system);
        for folder in FOLDERS_OF_A_PERSON {
            home.write(&format!("Projects/{folder}/work/letter"));
        }
        for variable in &variables {
            home.variables = vec![(*variable, home.path("Projects").into())];
            assert!(home.list_found().is_empty(), "{system:?} {variable}");
        }
    }
}
