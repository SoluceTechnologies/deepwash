use deepwash_core::exec::OwnerTools;
use deepwash_core::touch_id::{TouchIdError, read_touch_id};

use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::{Document, TouchIdEntry};
use crate::out::text::describe_touch_id;

pub fn show_touch_id(console: &mut Console) -> Result<Exit, Failure> {
    let found = read_touch_id(&OwnerTools::of_this_computer()).map_err(explain)?;
    if !console.writes_json {
        let text = describe_touch_id(&found, console.painter);
        return Ok(console.deliver(&text, Exit::Success));
    }
    let mut document = Document::new(Some("touchid"));
    document.touch_id = Some(TouchIdEntry::from(&found));
    Ok(console.deliver_document(&document, Exit::Success))
}

fn explain(error: TouchIdError) -> Failure {
    let exit = match error {
        TouchIdError::OtherSystem | TouchIdError::NotOffered { .. } => Exit::Unavailable,
        TouchIdError::NotKnown { .. } => Exit::SomeFailed,
    };
    Failure::new(exit, error)
}
