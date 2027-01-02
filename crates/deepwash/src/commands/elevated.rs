use deepwash_core::exec::{EntryAnswer, remove_as_the_administrator};

use crate::console::Console;
use crate::exit::Exit;

pub fn remove_one_entry(rule: &str, fingerprint: &str, console: &mut Console) -> Exit {
    let answer = remove_as_the_administrator(rule, fingerprint);
    let exit = match &answer {
        EntryAnswer::Removed => Exit::Success,
        EntryAnswer::LeftWhole { .. } => Exit::Refused,
        EntryAnswer::PartlyGone { .. } => Exit::SomeFailed,
    };
    console.deliver(&format!("{}\n", answer.write()), exit)
}
