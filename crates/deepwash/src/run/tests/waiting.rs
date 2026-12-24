use std::thread;
use std::time::Duration;

use crate::console::Console;
use crate::out::text::Painter;
use crate::run::waiting::{PATIENCE, tell_when_slow};

fn wait_for(work: Duration) -> String {
    let (mut results, mut messages) = (Vec::new(), Vec::new());
    let mut console = Console {
        results: &mut results,
        messages: &mut messages,
        painter: Painter::plain(),
        message_painter: Painter::plain(),
        writes_json: true,
        writes_details: false,
        are_results_on_screen: false,
        forget_typed_input: || Ok(()),
        read_answer: None,
    };
    let answer = tell_when_slow(&mut console, "Waiting.", || {
        thread::sleep(work);
        7
    });
    assert_eq!(answer, 7);
    assert!(results.is_empty());
    String::from_utf8(messages).unwrap()
}

#[test]
fn only_a_slow_work_is_announced_and_once() {
    assert_eq!(wait_for(Duration::ZERO), "");
    assert_eq!(wait_for(PATIENCE * 5 / 4), "Waiting.\n");
}
