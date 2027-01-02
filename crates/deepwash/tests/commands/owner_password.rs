use std::fs;
use std::io::Read;

use crate::answering::{Answered, answer};
use crate::guarded_script::{GuardedScript, Settings, send_signal};
use crate::made_up_system::{MadeUpSystem, PASSWORD, QUESTION_OF_SUDO};
use crate::owner::{APT, NIX};
use crate::support::{is_there, report_not_run};

fn run_in_a_terminal(system: &MadeUpSystem, password: &str) -> Option<Answered> {
    let settings = Settings {
        variables: &[("DEEPWASH_TEST_SYSTEM", system.write_root())],
        ..Settings::default()
    };
    let command = format!("cd /; \"$DEEPWASH\" clean --apply --select {APT} --select {NIX}");
    let Some(script) = GuardedScript::start(&system.home, &command, &settings) else {
        report_not_run("the program 'script' is not installed");
        return None;
    };
    let is_asked = |text: &[u8]| text.ends_with(b"[y/N] ");
    let typed = format!("y\n{password}");
    Some(answer(script, "", is_asked, &typed))
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn sudo_asks_once_after_the_answer_and_the_command_runs() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let Some(ran) = run_in_a_terminal(&system, &format!("{PASSWORD}\n")) else {
        return;
    };
    assert_eq!(ran.code, 0, "{}", ran.text);
    assert!(!is_there(&system.package()) && !is_there(&dead));
    assert_eq!(
        ran.text.matches(QUESTION_OF_SUDO).count(),
        1,
        "{}",
        ran.text
    );
    let (before, after) = ran.text.split_once("[y/N]").unwrap();
    assert!(!before.contains(QUESTION_OF_SUDO) && after.contains(QUESTION_OF_SUDO));
    for text in ["Runs: sudo -H /", "after sudo asks for your password: 1"] {
        assert!(before.contains(text), "{text}: {before}");
    }
    let expected = format!("-H -n -- {}/usr/bin/apt-get -o", system.root.display());
    assert!(system.read("sudo.log").starts_with(&expected));
    let of_the_question = system.read("variables-of-the-question");
    let mut lines = of_the_question.lines();
    let has_its_terminal = lines.any(|line| line == "TERM=xterm-256color");
    assert!(has_its_terminal, "{of_the_question}");
    let variables = system.read("variables");
    assert!(variables.contains("LC_ALL=C.UTF-8"), "{variables}");
    for of_the_account in ["HOME=", "TMPDIR=", "USER=", "LOGNAME="] {
        let mut lines = variables.lines();
        assert!(
            !lines.any(|line| line.starts_with(of_the_account)),
            "{variables}"
        );
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_wrong_password_skips_what_needs_it_and_the_rest_goes_on() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let Some(ran) = run_in_a_terminal(&system, "wrong\n") else {
        return;
    };
    assert_eq!(ran.code, 0, "{}", ran.text);
    assert!(is_there(&system.package()) && !is_there(&dead));
    let reason = "sudo gave no right of the administrator. To do it yourself, run: sudo -H /";
    assert!(ran.text.contains(reason), "{}", ran.text);
    assert!(!system.has("sudo.log") && !system.has("apt.log"));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_request_to_end_at_the_password_starts_nothing_and_gives_the_echo_back() {
    let system = MadeUpSystem::new();
    let dead = system.add_nix();
    let silent =
        "PATH=/usr/bin:/bin stty -echo < /dev/tty; : > \"$SYSTEM/asks\"; exec /bin/sleep 30";
    system.add_program("usr/bin/sudo", silent);
    let settings = Settings {
        variables: &[("DEEPWASH_TEST_SYSTEM", system.write_root())],
        ..Settings::default()
    };
    let command = format!(
        "cd /; sh -c 'echo $$ > \"$PID_FILE\"; exec \"$DEEPWASH\" clean --apply --yes \
         --select {APT} --select {NIX}'; echo \"code $?\"; stty -a"
    );
    let Some(mut script) = GuardedScript::start(&system.home, &command, &settings) else {
        report_not_run("the program 'script' is not installed");
        return;
    };
    system.wait_until_it_has("asks");
    let number = fs::read_to_string(&script.pid_file).unwrap();
    assert!(send_signal("TERM", number.trim()));
    script.wait_for_the_end().unwrap();
    let mut text = String::new();
    let mut output = script.program.stdout.take().unwrap();
    output.read_to_string(&mut text).unwrap();
    assert!(text.contains("code 143"), "{text}");
    let (_, settings) = text.split_once("code 143").unwrap();
    let settings: Vec<&str> = settings.split_whitespace().collect();
    assert!(settings.contains(&"echo"), "{settings:?}");
    assert!(!settings.contains(&"-echo"), "{settings:?}");
    assert!(is_there(&system.package()) && is_there(&dead));
    assert!(!system.has("apt.log") && !system.has("nix.log"));
}
