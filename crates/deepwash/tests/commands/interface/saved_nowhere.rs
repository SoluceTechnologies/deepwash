use super::live_terminal::{LiveTerminal, Settings};
use crate::saved_nowhere::OutsideAnyRepository;
use crate::support::{MadeUpHome, is_there};

#[test]
fn a_folder_that_git_does_not_vouch_for_needs_its_own_tick_and_y() {
    let (home, project) = (MadeUpHome::new(), OutsideAnyRepository::new());
    let root = project.root.to_str().unwrap();
    let settings = Settings {
        variables: &[("DEEPWASH_SANDBOX", root), ("ROOT", root)],
        ..Settings::default()
    };
    let command = "\"$DEEPWASH\" purge \"$ROOT\"";
    let Some(mut terminal) = LiveTerminal::open_with(&home, command, &settings) else {
        return;
    };
    terminal.wait_for("0 items ticked");
    terminal.type_text("a");
    terminal.wait_for("1 may hold data that exists nowhere else");
    terminal.wait_for("0 items ticked");
    terminal.type_text(" ");
    terminal.read_then_type("1 item ticked", "\r");
    terminal.wait_for("1 item may hold something that exists nowhere else");
    terminal.read_then_type("Goes for good", "\r");
    terminal.read_then_type("Press y to remove", "\r");
    terminal.wait_for("Enter does not count here");
    assert!(is_there(&project.dist));
    terminal.read_then_type("Press y to remove", "y");
    terminal.wait_for("Removed 1 item");
    assert!(!is_there(&project.dist));
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
}
