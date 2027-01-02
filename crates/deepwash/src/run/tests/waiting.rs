use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use deepwash_core::exec::ApplyEvent;
use deepwash_core::model::{CancelToken, Plan};

use crate::console::Console;
use crate::out::text::Painter;
use crate::run::Observer;
use crate::run::waiting::{PATIENCE, PROTECTED_FOLDERS_AWAITED, tell_when_slow};

fn listen_to(work: impl FnOnce(&mut Console)) -> String {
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
    work(&mut console);
    assert!(results.is_empty());
    String::from_utf8(messages).unwrap()
}

fn wait_for(work: Duration) -> String {
    listen_to(|console| {
        let answer = tell_when_slow(console, "Waiting.", || {
            thread::sleep(work);
            7
        });
        assert_eq!(answer, 7);
    })
}

#[test]
fn only_a_slow_work_is_announced_and_once() {
    assert_eq!(wait_for(Duration::ZERO), "");
    assert_eq!(wait_for(PATIENCE * 5 / 4), "Waiting.\n");
}

fn follow_removal(before: Duration, after: Duration) -> String {
    listen_to(|console| {
        let (sender, events) = mpsc::channel();
        thread::spawn(move || {
            thread::sleep(before);
            sender.send(ApplyEvent::GateOpened).unwrap();
            thread::sleep(after);
        });
        console.follow_removal(&Plan::default(), &CancelToken::new(), &events);
    })
}

#[test]
fn a_gate_that_opens_slowly_is_announced_once_and_only_until_it_is_open() {
    let slow = PATIENCE * 5 / 2;
    let told = format!("{PROTECTED_FOLDERS_AWAITED}\n");
    assert_eq!(follow_removal(slow, Duration::ZERO), told);
    assert_eq!(follow_removal(Duration::ZERO, slow), "");
}
