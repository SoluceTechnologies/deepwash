use super::{Interrupt, Reaction};

#[test]
fn the_first_interruption_cancels_and_the_second_leaves() {
    let interrupt = Interrupt::default();
    assert_eq!(interrupt.choose_reaction(), Reaction::Cancel);
    interrupt.cancel.cancel();
    assert!(matches!(interrupt.choose_reaction(), Reaction::Leave(_)));
}

#[test]
fn an_interruption_during_the_question_leaves_at_once() {
    let interrupt = Interrupt::default();
    let during = interrupt.wait_for_answer(|| interrupt.choose_reaction());
    assert!(matches!(during, Reaction::Leave(_)));
    assert_eq!(interrupt.choose_reaction(), Reaction::Cancel);
}
