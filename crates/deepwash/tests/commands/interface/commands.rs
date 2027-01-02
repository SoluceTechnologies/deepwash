use super::live_terminal::{LiveTerminal, Settings};
use crate::made_up_system::{MadeUpSystem, PASSWORD, QUESTION_OF_SUDO};
use crate::owner_secrets::{
    NAMES_THE_VARIABLE, SETTINGS, TOKEN, add_nix_that_repeats_its_settings, find_the_token_in_files,
};
use crate::support::is_there;

const TELLS_ITS_NUMBER: &str = "trap : INT; cd /; \
    sh -c 'echo $$ > \"$PID_FILE\"; exec \"$DEEPWASH\" clean'";
const LEAVES_THE_SCREEN: &str = "\u{1b}[?1049l";

fn open(system: &MadeUpSystem) -> Option<LiveTerminal> {
    let settings = Settings {
        variables: &[("DEEPWASH_TEST_SYSTEM", system.write_root())],
        is_in_sandbox: false,
        ..Settings::default()
    };
    LiveTerminal::open_with(&system.home, TELLS_ITS_NUMBER, &settings)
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

fn start_a_lasting_command() -> Option<(MadeUpSystem, LiveTerminal)> {
    let system = MadeUpSystem::new();
    system.add_lasting_nix();
    let mut terminal = open(&system)?;
    terminal.wait_for("0 items selected");
    terminal.type_text("/nix\r ");
    terminal.read_then_type("1 item selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
    terminal.read_then_type("Press Enter or y to remove", "\r");
    system.wait_until_it_has("started");
    Some((system, terminal))
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_command_outlives_an_interface_that_is_left_at_once() {
    let Some((system, mut terminal)) = start_a_lasting_command() else {
        return;
    };
    terminal.type_text("\u{3}");
    terminal.wait_for("Stopping");
    terminal.type_text("\u{3}");
    let ended = terminal.end();
    assert_eq!(ended.code, 130, "{}", ended.text);
    let after = ended.read_what_follows_the_screen();
    assert!(after.contains("goes on without Deepwash: "), "{after}");
    assert!(after.contains("user-bin/nix-collect-garbage"), "{after}");
    system.let_it_finish();
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_command_outlives_an_interface_that_is_asked_to_end_or_loses_its_terminal() {
    for signal in [Some("TERM"), Some("HUP"), None] {
        let Some((system, mut terminal)) = start_a_lasting_command() else {
            return;
        };
        match signal {
            Some(signal) => {
                assert!(terminal.signal(signal));
                terminal.end();
            }
            None => {
                terminal.close();
                terminal.wait_for_the_end_after_closing();
            }
        }
        system.let_it_finish();
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn nothing_starts_after_a_request_to_end_at_the_password() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let Some(mut terminal) = open(&system) else {
        return;
    };
    go_to_the_question_of_sudo(&mut terminal);
    assert!(terminal.signal("TERM"));
    let ended = terminal.end();
    assert_eq!(ended.code, 143, "{}", ended.text);
    ended.read_what_follows_the_screen();
    assert!(is_there(&system.package()) && is_there(&dead));
    assert!(!system.has("apt.log") && !system.has("nix.log"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_secret_in_the_settings_of_nix_is_on_no_page() {
    let system = MadeUpSystem::new();
    add_nix_that_repeats_its_settings(&system, 1);
    let settings = Settings {
        variables: &[
            ("DEEPWASH_TEST_SYSTEM", system.write_root()),
            (NAMES_THE_VARIABLE, SETTINGS),
        ],
        is_in_sandbox: false,
        ..Settings::default()
    };
    let command = TELLS_ITS_NUMBER.replace("clean'", "clean --debug'");
    let Some(mut terminal) = LiveTerminal::open_with(&system.home, &command, &settings) else {
        return;
    };
    terminal.wait_for("0 items selected");
    terminal.type_text("/nix\r ");
    let mut screens = vec![terminal.wait_for("1 item selected")];
    terminal.type_text("\r");
    screens.push(terminal.wait_for("Will be removed permanently"));
    terminal.read_then_type("Will be removed permanently", "\r");
    screens.push(terminal.wait_for("Press Enter or y to remove"));
    terminal.read_then_type("Press Enter or y to remove", "\r");
    screens.push(terminal.wait_for("nix-collect-garbage failed"));
    terminal.type_text("q");
    let ended = terminal.end();
    screens.push(ended.text);
    for screen in &screens {
        let words: String = screen.split_whitespace().collect();
        assert!(!words.contains(TOKEN), "{screen}");
    }
    assert!(screens[2].contains(NAMES_THE_VARIABLE), "{}", screens[2]);
    assert!(system.has("was-given"));
    let found = find_the_token_in_files(&system.home.sandbox, &system.root);
    assert!(found.is_empty(), "{found:?}");
}
