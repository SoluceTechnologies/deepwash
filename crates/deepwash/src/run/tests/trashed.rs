use std::collections::HashMap;

use deepwash_core::exec::Report;
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Plan, Size};

use super::fixtures::describe_item;
use crate::cli::Global;
use crate::exit::Exit;
use crate::out::json::describe_run;
use crate::run::{Findings, ItemResult};

#[test]
fn an_item_in_the_trash_is_no_error_and_neither_is_what_went_with_it() {
    let freed = Size::Exact(0);
    let skipped = || Outcome::Skipped("it is inside another one".into());
    let results = [
        ("/work/app", Outcome::Trashed),
        ("/work/app/inner", skipped()),
        ("/work/other", skipped()),
    ];
    let items = results.iter().map(|(id, _)| describe_item(id)).collect();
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
    let document = describe_run("purge", &Global::default(), &findings, None, Exit::Success);
    let errors: Vec<_> = document.errors.iter().map(|error| &error.id).collect();
    assert_eq!(errors, [&Some("/work/other".to_string())]);
    let result = document.items[0].result.as_ref().unwrap();
    assert_eq!((result.outcome, &result.reason), ("trashed", &None));
}
