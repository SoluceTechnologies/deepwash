use super::{SYSTEMS, load_book};
use crate::exec::find_owner_row;
use crate::model::{OwnerCommand, Risk};
use crate::rules::Rule;

fn list_rules_of_commands() -> impl Iterator<Item = (&'static Rule, OwnerCommand)> {
    let rules = load_book().iterate();
    rules.filter_map(|rule| Some((rule, rule.owner?)))
}

#[test]
fn every_command_has_one_rule_of_its_name() {
    let mut named: Vec<&str> = list_rules_of_commands()
        .map(|(_, command)| command.name())
        .collect();
    let mut expected = OwnerCommand::ALL.map(OwnerCommand::name);
    named.sort_unstable();
    expected.sort_unstable();
    assert_eq!(named, expected);
    for (rule, command) in list_rules_of_commands() {
        assert_eq!(rule.id, command.name());
        assert!(rule.places.is_empty(), "{}", rule.id);
    }
}

#[test]
fn the_source_of_a_rule_holds_the_page_of_its_row() {
    for (rule, command) in list_rules_of_commands() {
        let rows = SYSTEMS.into_iter();
        for row in rows.filter_map(|system| find_owner_row(command, system)) {
            let page = row.source.to_string();
            assert!(rule.sources.contains(&page), "{}: {page}", rule.id);
        }
    }
}

#[test]
fn no_command_of_the_book_is_ticked_by_default() {
    for (rule, command) in list_rules_of_commands() {
        for system in SYSTEMS {
            if find_owner_row(command, system).is_some() {
                assert!(!rule.is_ticked_by_default(system), "{}", rule.id);
            }
        }
    }
}

#[test]
fn a_command_that_takes_data_with_it_says_so() {
    let (snap, _) = list_rules_of_commands()
        .find(|(_, command)| *command == OwnerCommand::SnapOldRevisions)
        .unwrap();
    assert_eq!(snap.risk, Risk::Data);
}
