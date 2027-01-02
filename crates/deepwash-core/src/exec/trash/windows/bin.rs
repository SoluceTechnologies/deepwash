use std::io;
use std::path::Path;

use windows::Win32::UI::Shell::{
    SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW,
};
use windows::core::HSTRING;

use super::shell::run_with_the_shell;

#[allow(
    clippy::disallowed_methods,
    reason = "empties the Recycle Bin of this account, which the gate has cleared"
)]
pub fn empty_recycle_bin(disk: &Path) -> io::Result<()> {
    let disk = HSTRING::from(disk);
    let without_windows = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    run_with_the_shell(|| {
        unsafe { SHEmptyRecycleBinW(None, &disk, without_windows) }.map_err(io::Error::from)
    })?
}
