use super::live_terminal::LiveTerminal;
use crate::support::{MadeUpHome, is_there};

#[test]
fn the_state_is_renewed_until_the_page_is_left_and_nothing_is_written() {
    let home = MadeUpHome::new();
    let command = "\"$DEEPWASH\" status --watch --interval 3600";
    let Some(mut terminal) = LiveTerminal::open(&home, command) else {
        return;
    };
    terminal.wait_for(" of 100");
    terminal.wait_for("the busiest at ");
    terminal.type_text("\u{1b}[C");
    terminal.wait_for("Everything that was read");
    terminal.type_text("\u{1b}");
    terminal.wait_for("─ Network");
    terminal.type_text("q");
    let ended = terminal.end();
    assert_eq!(ended.code, 0, "{}", ended.text);
    ended.read_what_follows_the_screen();
    let dirs = home.locate_dirs();
    assert!(!is_there(&dirs.state) && !is_there(&dirs.cache));
}
