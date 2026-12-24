use super::live_terminal::{Ended, LiveTerminal, Settings};
use crate::support::{MadeUpHome, is_there};

fn run(command: &str, variables: &[(&str, &str)]) -> Option<Ended> {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let settings = Settings {
        variables,
        ..Settings::default()
    };
    let ended = LiveTerminal::open_with(&home, command, &settings)?.end();
    assert!(is_there(&target));
    Some(ended)
}

#[test]
fn panic_restores_terminal() {
    for place in ["screen", "scan"] {
        let variables = [("DEEPWASH_TEST_PANIC", place)];
        let Some(ended) = run("\"$DEEPWASH\" purge", &variables) else {
            return;
        };
        assert_eq!(ended.code, 101, "{place}: {}", ended.text);
        let after = ended.read_what_follows_the_screen();
        assert!(after.contains("asked by a test"), "{place}: {after}");
    }
}

#[test]
fn a_request_to_end_restores_the_terminal() {
    let ask =
        |signal: &str| format!("sh -c '(sleep 3; kill -{signal} $$) & exec \"$DEEPWASH\" purge'");
    for (signal, code) in [("TERM", 143), ("INT", 130)] {
        let Some(ended) = run(&ask(signal), &[]) else {
            return;
        };
        assert_eq!(ended.code, code, "{signal}: {}", ended.text);
        ended.read_what_follows_the_screen();
    }
}
