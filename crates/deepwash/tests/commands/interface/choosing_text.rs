use super::live_terminal::{LiveTerminal, Settings};
use crate::support::{MadeUpHome, is_there};

#[test]
fn an_option_about_the_output_or_the_removal_prints_text() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    for option in ["--no-tui", "--json", "--dry-run", "--debug", "--no-journal"] {
        let command = format!("\"$DEEPWASH\" purge {option}");
        let Some(terminal) = LiveTerminal::open(&home, &command) else {
            return;
        };
        let ended = terminal.end();
        assert_eq!(ended.code, 0, "{option}: {}", ended.text);
        assert!(!ended.used_the_screen(), "{option}");
        assert!(ended.text.contains("app"), "{option}: {}", ended.text);
    }
    assert!(is_there(&target));
}

#[test]
fn an_option_that_removes_asks_its_question_as_text() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let opened = LiveTerminal::open(&home, "\"$DEEPWASH\" purge --apply");
    let Some(mut terminal) = opened else {
        return;
    };
    terminal.wait_for("[y/N]");
    terminal.type_text("n\n");
    let ended = terminal.end();
    assert_eq!(ended.code, 0, "{}", ended.text);
    assert!(!ended.used_the_screen() && is_there(&target));
}

#[test]
fn a_pipe_or_a_terminal_that_cannot_draw_gets_text() {
    let home = MadeUpHome::new();
    home.create_project("app");
    let cases = [
        ("\"$DEEPWASH\" purge | cat", (100, 30), "xterm"),
        ("\"$DEEPWASH\" purge </dev/null", (100, 30), "xterm"),
        ("\"$DEEPWASH\" purge", (0, 0), "xterm"),
        ("\"$DEEPWASH\" purge", (100, 30), "dumb"),
        ("\"$DEEPWASH\" purge", (100, 30), ""),
        ("unset TERM; \"$DEEPWASH\" purge", (100, 30), "xterm"),
    ];
    for (command, size, terminal_name) in cases {
        let settings = Settings {
            size,
            variables: &[("TERM", terminal_name)],
            ..Settings::default()
        };
        let Some(terminal) = LiveTerminal::open_with(&home, command, &settings) else {
            return;
        };
        let ended = terminal.end();
        assert!(!ended.used_the_screen(), "{command} {size:?}");
        assert!(
            ended.text.contains("Nothing was removed."),
            "{}",
            ended.text
        );
    }
}

#[test]
fn a_small_terminal_names_the_option_for_text() {
    let home = MadeUpHome::new();
    let settings = Settings {
        size: (50, 14),
        ..Settings::default()
    };
    let opened = LiveTerminal::open_with(&home, "\"$DEEPWASH\" purge", &settings);
    let Some(mut terminal) = opened else {
        return;
    };
    let screen = terminal.wait_for("too small");
    assert!(screen.contains("--no-tui"), "{screen}");
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
}
