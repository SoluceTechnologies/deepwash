use super::live_terminal::{LiveTerminal, Settings};
use crate::support::is_there;
use crate::uninstall::Applications;

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn an_application_goes_with_its_data_from_the_interface() {
    let applications = Applications::new();
    let data = applications.leave_behind("org.acme.Draw");
    let data_folder = applications.system.home.locate(&[".local", "share"]);
    let settings = Settings {
        variables: &[
            ("DEEPWASH_TEST_SYSTEM", applications.system.write_root()),
            ("XDG_DATA_HOME", data_folder.to_str().unwrap()),
        ],
        ..Settings::default()
    };
    let command = "cd /; \"$DEEPWASH\" uninstall";
    let home = &applications.system.home;
    let Some(mut terminal) = LiveTerminal::open_with(home, command, &settings) else {
        return;
    };
    let screen = terminal.wait_for("0 items selected");
    assert!(screen.contains("› 6 Uninstall"), "{screen}");
    terminal.type_text("a");
    terminal.wait_for("choose each application yourself");
    terminal.type_text("/draw\r");
    terminal.wait_for("2 of 3 shown");
    terminal.type_text(" j ");
    terminal.read_then_type("2 items selected", "\r");
    terminal.read_then_type("Uninstall for good", "\r");
    let question = terminal.wait_for("Uninstall 1 application");
    assert!(question.contains("1 item left"), "{question}");
    assert!(applications.is_installed("org.acme.Draw"));
    terminal.read_then_type("Press y to go on", "y");
    terminal.wait_for("Removed 1 item");
    assert!(!applications.is_installed("org.acme.Draw"));
    assert!(applications.is_installed("org.acme.Notes"));
    let trash = [".local", "share", "Trash", "files", "org.acme.Draw"];
    assert!(is_there(&home.locate(&trash).join("config")));
    assert!(!is_there(&data.join("config")));
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
}
