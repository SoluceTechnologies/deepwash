use std::io::{self, IsTerminal};

use windows::Win32::System::Console::{
    CONSOLE_MODE, FlushConsoleInputBuffer, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE,
};

pub fn remember_terminal() {}

pub fn give_terminal_back() {}

pub fn is_terminal_gone() -> bool {
    !io::stdin().is_terminal()
}

pub fn forget_typed_input() -> io::Result<()> {
    let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) }?;
    let mut mode = CONSOLE_MODE::default();
    let is_console = unsafe { GetConsoleMode(input, &raw mut mode) }.is_ok();
    if is_console {
        unsafe { FlushConsoleInputBuffer(input) }?;
    }
    Ok(())
}
