use std::io;

use rustix::termios::{QueueSelector, tcflush};

pub fn forget_typed_input() -> io::Result<()> {
    Ok(tcflush(io::stdin(), QueueSelector::IFlush)?)
}
