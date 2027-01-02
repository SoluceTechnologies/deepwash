use std::io::{Read, Write};

use crate::guarded_script::GuardedScript;

pub struct Answered {
    pub code: i32,
    pub text: String,
}

pub fn answer(
    mut script: GuardedScript,
    typed_early: &str,
    is_asked: impl Fn(&[u8]) -> bool,
    answer: &str,
) -> Answered {
    let mut keyboard = script.program.stdin.take().unwrap();
    keyboard.write_all(typed_early.as_bytes()).unwrap();
    let mut output = script.program.stdout.take().unwrap();
    let (mut text, mut byte, mut is_answered) = (Vec::new(), [0], false);
    while output.read(&mut byte).unwrap() > 0 {
        text.push(byte[0]);
        if !is_answered && is_asked(&text) {
            keyboard.write_all(answer.as_bytes()).unwrap();
            is_answered = true;
        }
    }
    Answered {
        code: script.wait_for_the_end().unwrap(),
        text: String::from_utf8_lossy(&text).into_owned(),
    }
}
