use super::live_terminal::{LiveTerminal, Settings};
use crate::support::{MadeUpHome, create_file, is_there};

#[test]
fn old_output_of_an_active_project_waits_for_a_tick_by_hand() {
    let home = MadeUpHome::new();
    let active = home.create_project("active");
    create_file(&active.with_file_name("src").join("main.rs"), 1, 10);
    let command = "\"$DEEPWASH\" purge \"$HOME/Projects\"";
    let Some(mut terminal) = LiveTerminal::open_with(&home, command, &Settings::default()) else {
        return;
    };
    terminal.wait_for("0 items selected");
    terminal.wait_for("its project changed in the last 7 days");
    terminal.type_text(" ");
    terminal.read_then_type("1 item selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
    terminal.read_then_type("Permanently remove 1 item", "\r");
    terminal.wait_for("Removed 1 item");
    assert!(!is_there(&active));
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
}
