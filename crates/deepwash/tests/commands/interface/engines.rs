use deepwash_fake_engine::{FakeEngine, Reply, STOPPED, Stock};

use super::live_terminal::{LiveTerminal, Settings};
use crate::support::MadeUpHome;

fn open(home: &MadeUpHome, engine: &FakeEngine) -> Option<LiveTerminal> {
    let settings = Settings {
        variables: &[("ENGINE", &engine.host)],
        is_for_an_engine: true,
        ..Settings::default()
    };
    let command = "\"$DEEPWASH\" docker --host \"$ENGINE\"";
    LiveTerminal::open_with(home, command, &settings)
}

#[test]
fn the_ticked_objects_of_an_engine_go_after_the_confirmation() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let Some(mut terminal) = open(&home, &engine) else {
        return;
    };
    terminal.read_then_type("3 items selected", "\r");
    let screen = terminal.wait_for("Will be removed permanently");
    assert!(screen.contains("lost for good: 2.1 MB"), "{screen}");
    terminal.read_then_type("Will be removed permanently", "\r");
    terminal.wait_for("Press Enter or y to remove");
    assert_eq!(engine.list_changes(), [""; 0]);
    terminal.read_then_type("Press Enter or y to remove", "y");
    terminal.wait_for("Removed 3 items");
    assert_eq!(engine.list_changes().len(), 3);
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
}

#[test]
fn a_second_ctrl_c_leaves_a_removal_that_hangs() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    engine.reply(&format!("DELETE /containers/{STOPPED}"), Reply::Never);
    let Some(mut terminal) = open(&home, &engine) else {
        return;
    };
    terminal.read_then_type("3 items selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("still removing shop-web-1");
    terminal.type_text("\u{3}");
    terminal.wait_for("Ctrl-C leaves at once");
    terminal.type_text("\u{3}");
    let ended = terminal.end();
    assert_eq!(ended.code, 130, "{}", ended.text);
    let after = ended.read_what_follows_the_screen();
    assert!(after.contains("deepwash history"), "{after}");
}

#[test]
fn a_stopped_engine_gives_its_advice_and_its_code() {
    let (home, mut engine) = (MadeUpHome::new(), Stock::empty().serve());
    engine.stop();
    let Some(mut terminal) = open(&home, &engine) else {
        return;
    };
    terminal.wait_for("Deepwash never starts an engine");
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 4);
}

#[test]
fn emptying_an_engine_stays_a_text_command() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let settings = Settings {
        variables: &[("ENGINE", &engine.host)],
        is_for_an_engine: true,
        ..Settings::default()
    };
    let command = "\"$DEEPWASH\" docker --host \"$ENGINE\" --all";
    let Some(terminal) = LiveTerminal::open_with(&home, command, &settings) else {
        return;
    };
    let ended = terminal.end();
    assert!(!ended.used_the_screen(), "{}", ended.text);
    assert!(ended.text.contains("will be stopped: 1"), "{}", ended.text);
}
