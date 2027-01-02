use std::collections::HashMap;

use deepwash_core::exec::Report;
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, OwnerCommand, Plan, Size, Target};

use super::fixtures::describe_item;
use crate::cli::Global;
use crate::exit::Exit;
use crate::out::json::describe_run;
use crate::run::{Findings, ItemResult};

fn describe_removal(id: &str, packages: &[&str]) -> Item {
    Item {
        target: Target::Owner {
            command: OwnerCommand::AptRemove,
            command_line: Vec::new(),
            passed_on: Vec::new(),
            extra: packages.iter().map(ToString::to_string).collect(),
            place: None,
            also_changes: Vec::new(),
            shown: Some(String::new()),
        },
        ..describe_item(id)
    }
}

#[test]
fn an_application_that_went_with_another_one_is_no_error() {
    let skipped = || Outcome::Skipped("made up".into());
    let items = vec![
        describe_removal("mail", &["mail:native", "server"]),
        describe_removal("server", &["server:native"]),
        describe_removal("draw", &["draw:native"]),
    ];
    let results = [
        ("mail", Outcome::Removed),
        ("server", skipped()),
        ("draw", skipped()),
    ];
    let freed = Size::Exact(0);
    let results = results.map(|(id, outcome)| (id.into(), ItemResult { outcome, freed }));
    let findings = Findings {
        plan: Plan {
            items,
            ..Plan::default()
        },
        results: HashMap::from(results),
        report: Some(Report::default()),
        ..Findings::default()
    };
    let document = describe_run(
        "uninstall",
        &Global::default(),
        &findings,
        None,
        Exit::Success,
    );
    let errors: Vec<_> = document.errors.iter().map(|error| &error.id).collect();
    assert_eq!(errors, [&Some("draw".to_string())]);
}
