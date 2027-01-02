use std::fs;
use std::io::{Read, Write};

use crate::guarded_script::{GuardedScript, Settings, send_signal, wait_until_gone};
use crate::made_up_system::MadeUpSystem;
use crate::support::report_not_run;

const TELLS_ITS_NUMBER: &str = "trap : INT; cd /; \
    sh -c 'echo $$ > \"$PID_FILE\"; exec \"$DEEPWASH\" clean --apply --yes --select owner:nix-garbage'";
const CTRL_C: &str = "\u{3}";

struct Running {
    system: MadeUpSystem,
    script: GuardedScript,
}

impl Running {
    fn start() -> Option<Self> {
        let system = MadeUpSystem::new();
        system.add_lasting_nix();
        let settings = Settings {
            variables: &[("DEEPWASH_TEST_SYSTEM", system.write_root())],
            ..Settings::default()
        };
        let Some(script) = GuardedScript::start(&system.home, TELLS_ITS_NUMBER, &settings) else {
            report_not_run("the program 'script' is not installed");
            return None;
        };
        system.wait_until_it_has("started");
        Some(Self { system, script })
    }

    fn press_ctrl_c(&mut self) {
        let keyboard = self.script.program.stdin.as_mut().unwrap();
        keyboard.write_all(CTRL_C.as_bytes()).unwrap();
        keyboard.flush().unwrap();
    }

    fn wait_for(&mut self, expected: &str) {
        let output = self.script.program.stdout.as_mut().unwrap();
        let (mut text, mut byte) = (Vec::new(), [0]);
        while !text.ends_with(expected.as_bytes()) {
            let count = output.read(&mut byte).unwrap();
            assert!(count > 0, "{}", String::from_utf8_lossy(&text));
            text.push(byte[0]);
        }
    }

    fn read_number(&self) -> String {
        let number = fs::read_to_string(&self.script.pid_file).unwrap();
        number.trim().into()
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_command_ends_by_itself_after_a_second_ctrl_c_and_is_named() {
    let Some(mut running) = Running::start() else {
        return;
    };
    running.press_ctrl_c();
    running.wait_for("Cancelling.");
    running.press_ctrl_c();
    running.script.wait_for_the_end().unwrap();
    let mut text = String::new();
    let mut output = running.script.program.stdout.take().unwrap();
    output.read_to_string(&mut text).unwrap();
    let words: Vec<&str> = text.split_whitespace().collect();
    let text = words.join(" ");
    assert!(text.contains("goes on without Deepwash: "), "{text}");
    assert!(text.contains("user-bin/nix-collect-garbage"), "{text}");
    running.system.let_it_finish();
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_command_ends_by_itself_after_a_signal() {
    for signal in ["TERM", "HUP", "KILL"] {
        let Some(mut running) = Running::start() else {
            return;
        };
        assert!(send_signal(signal, &running.read_number()));
        running.script.wait_for_the_end().unwrap();
        running.system.let_it_finish();
    }
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build takes its programs from a made-up system"
)]
fn a_command_ends_by_itself_after_its_terminal_was_closed() {
    let Some(mut running) = Running::start() else {
        return;
    };
    running.script.program.kill().unwrap();
    running.script.program.wait().unwrap();
    wait_until_gone(&running.read_number());
    running.system.let_it_finish();
}
