use std::io::{self, IsTerminal};
use std::os::fd::AsFd;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::termios::{QueueSelector, tcflush};

const AT_ONCE: Timespec = Timespec {
    tv_sec: 0,
    tv_nsec: 0,
};

pub fn forget_typed_input() -> io::Result<()> {
    Ok(tcflush(io::stdin(), QueueSelector::IFlush)?)
}

pub fn is_terminal_gone() -> bool {
    let input = io::stdin();
    !input.is_terminal() || is_hung_up(&input)
}

fn is_hung_up(input: &impl AsFd) -> bool {
    let mut asked = [PollFd::new(input, PollFlags::IN)];
    let is_answered = poll(&mut asked, Some(&AT_ONCE)).is_ok();
    is_answered && asked[0].revents().contains(PollFlags::HUP)
}

#[cfg(test)]
mod tests;
