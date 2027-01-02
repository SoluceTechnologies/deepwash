mod linux;
mod macos;
mod windows;

use super::task::Row;
use crate::safety::System;

pub(super) fn list_rows(system: System) -> &'static [Row] {
    match system {
        System::Linux => linux::ROWS,
        System::MacOs => macos::ROWS,
        System::Windows => windows::ROWS,
    }
}
