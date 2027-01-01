use deepwash_core::model::CancelToken;
use serde_json::Value;

use super::fixtures::{Streams, create_project, find_made_up_home, open_console};
use crate::cli::AnalyzeArgs;
use crate::commands::analyze::analyze;
use crate::exit::Exit;

#[test]
fn a_cancelled_walk_gives_130_and_says_that_sizes_are_at_least() {
    let name =
        "commands::tests::analyses::a_cancelled_walk_gives_130_and_says_that_sizes_are_at_least";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    create_project(&home);
    let arguments = AnalyzeArgs {
        path: Some(home),
        depth: None,
    };
    let cancel = CancelToken::new();
    cancel.cancel();
    let run = |writes_json| {
        let (mut results, mut messages) = (Vec::new(), Vec::new());
        let streams = Streams {
            results: &mut results,
            messages: &mut messages,
            are_results_on_screen: false,
        };
        let mut console = open_console(streams, writes_json, None);
        let exit = analyze(&arguments, &cancel, &mut console).unwrap();
        assert_eq!(exit, Exit::Cancelled);
        String::from_utf8(results).unwrap()
    };
    let document: Value = serde_json::from_str(&run(true)).unwrap();
    assert_eq!(document["cancelled"], true);
    assert_eq!(document["complete"], false);
    assert_eq!(document["tree"]["state"], "partly_read");
    assert!(run(false).contains("Cancelled before everything was read"));
}
