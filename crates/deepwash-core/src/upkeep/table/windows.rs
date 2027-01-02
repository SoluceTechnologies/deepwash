use crate::model::OwnerCommand;
use crate::safety::System;
use crate::upkeep::checks::offer_on_request;
use crate::upkeep::checks::windows::{optimization, restart, startup};
use crate::upkeep::task::{Row, UpkeepAction, UpkeepTask};

const REPORT: UpkeepTask = UpkeepTask {
    id: "",
    name: "",
    system: System::Windows,
    changes: "Nothing. This is a report",
    why: "",
    source: "",
    action: UpkeepAction::Report { shows_more: "" },
};

pub(super) const ROWS: &[Row] = &[
    Row {
        check: optimization::check,
        task: UpkeepTask {
            id: "drive-optimization",
            name: "Let Windows optimise the drives",
            changes: "Windows chooses for each drive. It tells a solid-state drive which space is free, and puts the pieces of files together on a hard disk",
            why: "Windows does this by itself while the computer is not in use. A computer that runs on battery or is rarely idle can miss it",
            source: "https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/defrag",
            action: UpkeepAction::Command(OwnerCommand::OptimizeDrives),
            ..REPORT
        },
    },
    Row {
        check: offer_on_request,
        task: UpkeepTask {
            id: "dns-cache",
            name: "Forget stored addresses of web sites",
            changes: "The computer asks again for the address of each site that you open",
            why: "Only useful when a site does not open, or opens the wrong page, since its address changed",
            source: "https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/ipconfig",
            action: UpkeepAction::Command(OwnerCommand::ForgetNames),
            ..REPORT
        },
    },
    Row {
        check: startup::check,
        task: UpkeepTask {
            id: "broken-startup-entries",
            name: "Programs to start at login that are gone",
            why: "At each login, Windows is told to start a program that is not there any more",
            source: "https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys",
            action: UpkeepAction::Report {
                shows_more: r"reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            },
            ..REPORT
        },
    },
    Row {
        check: restart::check,
        task: UpkeepTask {
            id: "waiting-restart",
            name: "Updates that wait for a restart",
            why: "Such an update is only complete after the restart",
            source: "https://learn.microsoft.com/en-us/archive/blogs/hansr/how-to-detect-if-a-reboot-is-needed-after-installing-a-patch",
            action: UpkeepAction::Report {
                shows_more: "start ms-settings:windowsupdate",
            },
            ..REPORT
        },
    },
];
