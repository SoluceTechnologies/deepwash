use super::live_terminal::{Ended, LiveTerminal, PURGE_THAT_TELLS_ITS_NUMBER, Settings};
use crate::support::{MadeUpHome, is_there, report_not_run};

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
    if !cfg!(debug_assertions) {
        return report_not_run("the panics that a test can ask for exist in debug builds only");
    }
    for place in ["screen", "scan", "input"] {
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
    for (signal, code) in [("TERM", 143), ("INT", 130), ("HUP", 129)] {
        let home = MadeUpHome::new();
        let target = home.create_project("app");
        let Some(terminal) = LiveTerminal::open(&home, PURGE_THAT_TELLS_ITS_NUMBER) else {
            return;
        };
        terminal.wait_for("1 item ticked");
        assert!(terminal.signal(signal));
        let ended = terminal.end();
        assert_eq!(ended.code, code, "{signal}: {}", ended.text);
        ended.read_what_follows_the_screen();
        assert!(is_there(&target));
    }
}

#[test]
fn a_closed_terminal_ends_the_program_even_when_the_signal_is_ignored() {
    for ignore in ["", "trap '' HUP; "] {
        let home = MadeUpHome::new();
        home.create_project("app");
        let command = format!("{ignore}{PURGE_THAT_TELLS_ITS_NUMBER}");
        let Some(mut terminal) = LiveTerminal::open(&home, &command) else {
            return;
        };
        terminal.wait_for("1 item ticked");
        terminal.close();
        terminal.wait_for_the_end_after_closing();
    }
}
