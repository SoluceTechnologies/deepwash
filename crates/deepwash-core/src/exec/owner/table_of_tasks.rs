use super::row::{Emptied, OwnerRow};
use super::table::NO_ROW;
use crate::model::OwnerCommand;
use crate::safety::System;

const FORGET_NAMES: OwnerRow = OwnerRow {
    command: OwnerCommand::ForgetNames,
    empties: Emptied::Nothing,
    ..NO_ROW
};

pub(super) const ROWS_OF_TASKS: &[OwnerRow] = &[
    OwnerRow {
        program: "resolvectl",
        arguments: &["flush-caches"],
        sources: &[
            "https://www.freedesktop.org/software/systemd/man/latest/resolvectl.html",
            "https://github.com/systemd/systemd/blob/v260/src/resolve/resolved-bus.c",
        ],
        ..FORGET_NAMES
    },
    OwnerRow {
        system: System::MacOs,
        program: "killall",
        arguments: &["-HUP", "mDNSResponder"],
        needs_administrator: true,
        sources: &["https://support.apple.com/en-us/101481"],
        ..FORGET_NAMES
    },
    OwnerRow {
        system: System::Windows,
        program: "ipconfig",
        arguments: &["/flushdns"],
        is_part_of_the_system: true,
        sources: &[
            "https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/ipconfig",
        ],
        ..FORGET_NAMES
    },
    OwnerRow {
        command: OwnerCommand::UpdateFileTypes,
        program: "update-mime-database",
        arguments: &["{place}"],
        empties: Emptied::WritesIn("~/.local/share/mime"),
        sources: &[
            "https://manpages.debian.org/unstable/shared-mime-info/update-mime-database.1.en.html",
            "https://gitlab.freedesktop.org/xdg/shared-mime-info/-/blob/2.4/src/update-mime-database.cpp",
        ],
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::UpdateApplicationsOfFileTypes,
        program: "update-desktop-database",
        arguments: &["--quiet", "{place}"],
        empties: Emptied::WritesIn("~/.local/share/applications"),
        sources: &[
            "https://manpages.debian.org/unstable/desktop-file-utils/update-desktop-database.1.en.html",
        ],
        ..NO_ROW
    },
];
