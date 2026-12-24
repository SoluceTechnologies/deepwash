use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::journal::Outcome;
use crate::model::Size;
use crate::sanitize::clean_text;

pub fn turn_panic_into_failure(
    remove: impl FnOnce() -> Result<Size, Outcome>,
) -> Result<Size, Outcome> {
    catch_unwind(AssertUnwindSafe(remove)).unwrap_or_else(|panic| {
        let cause = clean_text(read_message(panic.as_ref()).as_ref());
        Err(Outcome::Failed(format!(
            "Deepwash stopped in the middle of this item, so part of it may be gone: {cause}. This is a defect in Deepwash, please report it"
        )))
    })
}

fn read_message(panic: &(dyn Any + Send)) -> &str {
    let text = panic.downcast_ref::<&str>().copied();
    text.or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("unknown cause")
}
