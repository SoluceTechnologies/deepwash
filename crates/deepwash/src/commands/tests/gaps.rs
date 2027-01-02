use deepwash_core::model::{CancelToken, Tool};

use super::fixtures::{create_project, find_made_up_home, find_made_up_home_for_engines};
use super::incomplete_engines::Deaf;
use super::two_engines::TwoEngines;
use crate::cli::{ItemChoice, PurgeArgs};
use crate::commands::SearchArguments;
use crate::exit::Exit;

#[test]
fn a_terminal_still_asks_for_the_name_that_an_option_gave() {
    let name = "commands::tests::gaps::a_terminal_still_asks_for_the_name_that_an_option_gave";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    let arguments = ["--all", "--apply", "--confirm", "default"];
    for (answer, changes) in [
        ("", false),
        ("y", false),
        ("other", false),
        ("default", true),
    ] {
        let talk = engines.talk_to_the_first(&arguments, Some(answer)).unwrap();
        assert_eq!(talk.exit, Exit::Success, "{}", talk.messages);
        assert!(
            talk.messages.contains("name of the engine"),
            "{}",
            talk.messages
        );
        assert_eq!(engines.count_changes()[0] > 0, changes, "{answer:?}");
    }
}

#[test]
fn the_filters_of_the_command_line_hold_for_every_scan() {
    let name = "commands::tests::gaps::the_filters_of_the_command_line_hold_for_every_scan";
    let Some(home) = find_made_up_home(name) else {
        return;
    };
    create_project(&home);
    let count_shown_and_hidden = |older_than| {
        let choice = ItemChoice {
            older_than,
            ..ItemChoice::default()
        };
        let arguments = SearchArguments {
            purge: PurgeArgs {
                choice,
                ..PurgeArgs::default()
            },
            ..SearchArguments::default()
        };
        let no_choice = ItemChoice::default();
        let found = arguments.search(Tool::Purge, &no_choice, &mut Deaf, &CancelToken::new());
        let plan = found.unwrap().1.plan;
        (plan.items.len(), plan.hidden.len())
    };
    assert_eq!(count_shown_and_hidden(None), (1, 0));
    assert_eq!(count_shown_and_hidden(Some(60)), (0, 1));
}
