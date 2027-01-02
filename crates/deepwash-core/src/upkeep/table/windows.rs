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
    needs_administrator: false,
    action: UpkeepAction::Report { shows_more: "" },
    later: None,
};

pub(super) const ROWS: &[Row] = &[
    Row {
        check: startup::check,
        task: UpkeepTask {
            id: "broken-startup-entries",
            name: "Programs to start at login that are gone",
            why: "Windows is told to start a program at each login, and the program is not there",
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
            why: "An update that waits for a restart is not complete before it",
            source: "https://learn.microsoft.com/en-us/archive/blogs/hansr/how-to-detect-if-a-reboot-is-needed-after-installing-a-patch",
            action: UpkeepAction::Report {
                shows_more: "start ms-settings:windowsupdate",
            },
            ..REPORT
        },
    },
    Row {
        check: optimization::check,
        task: UpkeepTask {
            id: "drive-optimization",
            name: "Optimisation of the drives",
            changes: "Tells solid-state drives which blocks are free, and puts the files of hard disks together. Windows chooses for each drive",
            why: "Windows does this by itself about every week. When it has not, free blocks stay unknown to a solid-state drive and files stay in pieces on a hard disk",
            source: "https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/defrag",
            needs_administrator: true,
            action: UpkeepAction::Report {
                shows_more: "dfrgui",
            },
            later: Some("Runs defrag /C /O"),
            ..REPORT
        },
    },
    Row {
        check: offer_on_request,
        task: UpkeepTask {
            id: "dns-cache",
            name: "Addresses of names that this computer remembers",
            changes: "Forgets the addresses that Windows remembers. It asks for each of them again",
            why: "Only useful when a name leads to the wrong address, after the address of a server changed",
            source: "https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/ipconfig",
            needs_administrator: true,
            action: UpkeepAction::Report {
                shows_more: "ipconfig /displaydns",
            },
            later: Some("Runs ipconfig /flushdns"),
            ..REPORT
        },
    },
    Row {
        check: offer_on_request,
        task: UpkeepTask {
            id: "system-files",
            name: "Files of Windows itself",
            why: "Damaged files of Windows can make parts of it stop working. The command needs administrator rights and only looks",
            source: "https://support.microsoft.com/en-us/topic/use-the-system-file-checker-tool-to-repair-missing-or-corrupted-system-files-79aa86cb-ca52-166a-92a3-966e85d4094e",
            needs_administrator: true,
            action: UpkeepAction::Report {
                shows_more: "sfc /verifyonly",
            },
            ..REPORT
        },
    },
];
