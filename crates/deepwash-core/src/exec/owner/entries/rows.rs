use crate::exec::owner::row::{Emptied, OwnerQuestion, OwnerRow, Reading};
use crate::exec::owner::table::{NO_QUESTION, NO_ROW, TIME_WITH_A_LOCK};
use crate::model::OwnerCommand;
use crate::safety::System;

const ENTRIES: Option<OwnerQuestion> = Some(OwnerQuestion {
    reading: Reading::EntriesOfTheAdministrator,
    ..NO_QUESTION
});

pub(in crate::exec::owner) const SYSTEM_CACHES: OwnerRow = OwnerRow {
    command: OwnerCommand::SystemCaches,
    system: System::MacOs,
    program: "deepwash",
    arguments: &["elevated", "system-caches", "--expect", "{1}"],
    needs_administrator: true,
    empties: Emptied::Whole("/Library/Caches/{0}"),
    question: ENTRIES,
    longest_time: TIME_WITH_A_LOCK,
    sources: &[
        "https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/FileSystemProgrammingGuide/MacOSXDirectories/MacOSXDirectories.html",
    ],
    ..NO_ROW
};

pub(in crate::exec::owner) const WINDOWS_TEMP: OwnerRow = OwnerRow {
    command: OwnerCommand::WindowsTemp,
    system: System::Windows,
    needs_administrator: true,
    empties: Emptied::Whole("%SystemRoot%/Temp/{0}"),
    question: ENTRIES,
    sources: &[
        "https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/cleanmgr",
        "https://learn.microsoft.com/en-us/troubleshoot/windows-server/installing-updates-features-roles/error-0x800f0922-uninstall-role-feature",
    ],
    ..NO_ROW
};
