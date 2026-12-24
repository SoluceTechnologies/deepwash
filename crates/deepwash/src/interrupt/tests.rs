use std::io;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::{Interrupt, Reaction};

#[test]
fn the_first_interruption_cancels_and_the_second_leaves() {
    let interrupt = Interrupt::default();
    assert_eq!(interrupt.choose_reaction(), Reaction::Cancel);
    interrupt.cancel.cancel();
    assert_eq!(interrupt.choose_reaction(), Reaction::Leave);
}

#[test]
fn an_answer_is_given_back_as_it_was_typed() {
    let answer = Interrupt::default().wait_for_answer(|| Ok("y\n".into()));
    assert_eq!(answer.unwrap(), "y\n");
}

#[test]
fn an_interruption_ends_the_wait_even_when_the_reading_goes_on() {
    let interrupt = Interrupt::default();
    let (_never_used, keyboard) = mpsc::channel::<String>();
    let canceller = interrupt.cancel.clone();
    let person = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        canceller.cancel();
    });
    let read = move || keyboard.recv().map_err(io::Error::other);
    let error = interrupt.wait_for_answer(read).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    person.join().unwrap();
}

#[test]
fn an_answer_that_comes_after_the_interruption_does_not_count() {
    let interrupt = Interrupt::default();
    let canceller = interrupt.cancel.clone();
    let read = move || {
        canceller.cancel();
        Ok("y\n".into())
    };
    assert!(interrupt.wait_for_answer(read).is_err());
}
