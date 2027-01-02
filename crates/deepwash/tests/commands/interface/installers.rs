use super::live_terminal::LiveTerminal;
use crate::installer::add_installer;
use crate::support::{MadeUpHome, is_there};

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build lists new installers"
)]
fn an_installer_goes_to_the_trash_from_the_interface() {
    let home = MadeUpHome::new();
    let (file, other) = (add_installer(&home, "a.deb"), add_installer(&home, "b.deb"));
    let Some(mut terminal) = LiveTerminal::open(&home, "\"$DEEPWASH\" installer") else {
        return;
    };
    let screen = terminal.wait_for("0 items selected");
    assert!(screen.contains("› 5 Installer"), "{screen}");
    terminal.type_text("/a.deb\r ");
    terminal.read_then_type("1 item selected", "\r");
    terminal.read_then_type("Will be moved to the Trash", "\r");
    assert!(is_there(&file));
    terminal.read_then_type("Press Enter or y to move to the Trash", "\r");
    terminal.wait_for("Moved to the Trash at");
    assert!(!is_there(&file) && is_there(&other));
    let waiting = home.locate(&[".own", "data", "Trash", "files", "a.deb"]);
    assert!(is_there(&waiting));
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
}
