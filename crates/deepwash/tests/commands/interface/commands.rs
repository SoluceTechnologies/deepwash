use super::live_terminal::{LiveTerminal, Settings};
use crate::made_up_system::{MadeUpSystem, PASSWORD, QUESTION_OF_SUDO};
use crate::support::is_there;

const LEAVES_THE_SCREEN: &str = "\u{1b}[?1049l";

fn open(system: &MadeUpSystem) -> Option<LiveTerminal> {
    let settings = Settings {
        variables: &[("DEEPWASH_TEST_SYSTEM", system.write_root())],
        is_in_sandbox: false,
        ..Settings::default()
    };
    LiveTerminal::open_with(
        &system.home,
        "trap : INT; cd /; \"$DEEPWASH\" clean",
        &settings,
    )
}

fn go_to_the_question_of_sudo(terminal: &mut LiveTerminal) {
    terminal.wait_for("0 items selected");
    terminal.type_text("a");
    terminal.read_then_type("2 items selected", "\r");
    let review = terminal.wait_for("Will be removed permanently");
    assert!(review.contains("usr/bin/apt-get"), "{review}");
    terminal.wait_for("after sudo asks for your password: 1");
    terminal.read_then_type("Will be removed permanently", "\r");
    let question = terminal.wait_for("Press Enter or y to remove");
    assert!(question.contains("Runs: sudo"), "{question}");
    assert!(!question.contains(QUESTION_OF_SUDO));
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for(QUESTION_OF_SUDO);
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn the_screen_is_given_back_while_sudo_asks_and_taken_again() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let Some(mut terminal) = open(&system) else {
        return;
    };
    go_to_the_question_of_sudo(&mut terminal);
    assert!(is_there(&system.package()) && is_there(&dead));
    terminal.type_text(&format!("{PASSWORD}\n"));
    terminal.wait_for("Removed 2 items");
    assert!(!is_there(&system.package()) && !is_there(&dead));
    terminal.type_text("q");
    let ended = terminal.end();
    assert_eq!(ended.code, 0, "{}", ended.text);
    ended.read_what_follows_the_screen();
    assert_eq!(ended.text.matches(LEAVES_THE_SCREEN).count(), 2);
    let before = ended.text.split(QUESTION_OF_SUDO).next().unwrap();
    assert!(before.contains(LEAVES_THE_SCREEN));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_refused_password_removes_nothing_that_needs_it_and_the_rest_goes_on() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let Some(mut terminal) = open(&system) else {
        return;
    };
    go_to_the_question_of_sudo(&mut terminal);
    terminal.type_text("wrong\n");
    let screen = terminal.wait_for("Removed 1 item");
    assert!(screen.contains("To do it yourself, run:"), "{screen}");
    assert!(is_there(&system.package()) && !is_there(&dead));
    terminal.type_text("q");
    let ended = terminal.end();
    ended.read_what_follows_the_screen();
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn ctrl_c_at_the_password_stops_the_run_and_brings_the_interface_back() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let Some(mut terminal) = open(&system) else {
        return;
    };
    go_to_the_question_of_sudo(&mut terminal);
    terminal.type_text("\u{3}");
    let screen = terminal.wait_for("› result");
    assert!(screen.contains("cancelled"), "{screen}");
    assert!(is_there(&system.package()) && is_there(&dead));
    assert!(!system.has("apt.log") && !system.has("nix.log"));
    terminal.type_text("q");
    let ended = terminal.end();
    ended.read_what_follows_the_screen();
}
