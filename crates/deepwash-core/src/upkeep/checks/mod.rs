pub(super) mod folders;
mod program;

pub(super) mod linux;
pub(super) mod macos;
pub(super) mod windows;

use super::answer::Answer;
use super::computer::Computer;

pub(super) fn offer_on_request(_computer: &Computer) -> Answer {
    Answer::on_request()
}
