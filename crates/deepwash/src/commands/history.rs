use deepwash_core::journal::history;

use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::{Document, list_runs};
use crate::out::text::describe_history;
use crate::out::words::say_count;
use crate::session::Session;

pub fn show_history(console: &mut Console) -> Result<Exit, Failure> {
    let session = Session::open()?;
    let history = history(&session.dirs).map_err(|error| Failure::new(Exit::SomeFailed, error))?;
    if !console.writes_json {
        let text = describe_history(&history, console.painter);
        return Ok(console.deliver(&text, Exit::Success));
    }
    let mut document = Document::new(Some("history"), true);
    document.runs = Some(list_runs(&history));
    if history.unreadable_lines > 0 {
        let lines = say_count(history.unreadable_lines, "line");
        document
            .notes
            .push(format!("{lines} of the journal could not be read"));
    }
    Ok(console.deliver_document(&document, Exit::Success))
}
