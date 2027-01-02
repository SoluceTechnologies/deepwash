use std::time::Duration;

use super::row::{Emptied, OwnerRow};
use super::table::NO_ROW;
use crate::model::OwnerCommand;
use crate::safety::System;

const TIME_FOR_EVERY_DRIVE: Duration = Duration::from_secs(4 * 3_600);

const FORGET_NAMES: OwnerRow = OwnerRow {
    command: OwnerCommand::ForgetNames,
    needs_administrator: true,
    empties: Emptied::Nothing,
    ..NO_ROW
};

pub(super) const ROWS_OF_TASKS: &[OwnerRow] = &[
    OwnerRow {
        program: "resolvectl",
        arguments: &["flush-caches"],
        sources: &["https://www.freedesktop.org/software/systemd/man/latest/resolvectl.html"],
        ..FORGET_NAMES
    },
    OwnerRow {
        system: System::MacOs,
        program: "killall",
        arguments: &["-HUP", "mDNSResponder"],
        sources: &["https://support.apple.com/en-us/101481"],
        ..FORGET_NAMES
    },
    OwnerRow {
        system: System::Windows,
        program: "ipconfig",
        arguments: &["/flushdns"],
        sources: &[
            "https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/ipconfig",
        ],
        ..FORGET_NAMES
    },
    OwnerRow {
        command: OwnerCommand::UpdateFileTypes,
        program: "update-mime-database",
        arguments: &["{place}"],
        empties: Emptied::OnlyWritesIn("~/.local/share/mime"),
        sources: &[
            "https://manpages.debian.org/unstable/shared-mime-info/update-mime-database.1.en.html",
        ],
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::UpdateApplicationsOfFileTypes,
        program: "update-desktop-database",
        arguments: &["--quiet", "{place}"],
        empties: Emptied::OnlyWritesIn("~/.local/share/applications"),
        sources: &[
            "https://manpages.debian.org/unstable/desktop-file-utils/update-desktop-database.1.en.html",
        ],
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::OptimizeDrives,
        system: System::Windows,
        program: "defrag",
        arguments: &["/C", "/O"],
        needs_administrator: true,
        empties: Emptied::Nothing,
        longest_time: TIME_FOR_EVERY_DRIVE,
        sources: &[
            "https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/defrag",
        ],
        ..NO_ROW
    },
];
