use std::io;

use super::Agreement;
use crate::console::{AnswerReader, Console};
use crate::exit::Failure;
use crate::out::text::Painter;

pub fn show_list(
    console: &mut Console,
    describe: &dyn Fn(Painter) -> String,
    will_ask: bool,
) -> Result<(), Failure> {
    if !console.writes_json {
        let text = describe(console.painter);
        console.show(&text).map_err(refuse_unseen)?;
    }
    let is_seen = !console.writes_json && console.are_results_on_screen;
    if will_ask && !is_seen {
        let text = describe(Painter::plain());
        console.ask(&text).map_err(refuse_unseen)?;
    }
    Ok(())
}

pub fn ask(
    console: &mut Console,
    read_answer: AnswerReader,
    question: &str,
    agreement: &Agreement,
) -> Result<bool, Failure> {
    (console.forget_typed_input)().map_err(refuse_earlier_answers)?;
    console.ask(question).map_err(refuse_unseen)?;
    Ok(read_answer().is_ok_and(|answer| agreement.is_reached_by(&answer)))
}

fn refuse_earlier_answers(error: io::Error) -> Failure {
    Failure::refused(format!(
        "what was typed before the question cannot be put aside: {error}. Try again, or add --yes to go on without a question"
    ))
}

fn refuse_unseen(error: io::Error) -> Failure {
    Failure::refused(format!(
        "what would be removed or changed cannot be shown: {error}. Run the command again where its output can be read"
    ))
}
