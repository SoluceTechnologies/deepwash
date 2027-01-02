use crate::safety::System;
use crate::upkeep::checks::macos::{launch_agents, preferences};
use crate::upkeep::checks::offer_on_request;
use crate::upkeep::task::{Row, UpkeepAction, UpkeepTask};

const REPORT: UpkeepTask = UpkeepTask {
    id: "",
    name: "",
    system: System::MacOs,
    changes: "Nothing. This is a report",
    why: "",
    source: "",
    needs_administrator: false,
    action: UpkeepAction::Report { shows_more: "" },
    later: None,
};

pub(super) const ROWS: &[Row] = &[
    Row {
        check: launch_agents::check,
        task: UpkeepTask {
            id: "broken-launch-agents",
            name: "Background programs that are gone",
            why: "launchd is told to start a program that is not there",
            source: "https://keith.github.io/xcode-man-pages/launchd.plist.5.html",
            action: UpkeepAction::Report {
                shows_more: "ls ~/Library/LaunchAgents /Library/LaunchAgents /Library/LaunchDaemons",
            },
            ..REPORT
        },
    },
    Row {
        check: preferences::check,
        task: UpkeepTask {
            id: "damaged-preferences",
            name: "Settings files that cannot be read",
            why: "The file is no valid property list, so the application cannot read the settings in it",
            source: "https://keith.github.io/xcode-man-pages/plutil.1.html",
            action: UpkeepAction::Report {
                shows_more: "plutil -lint -s ~/Library/Preferences/*.plist",
            },
            ..REPORT
        },
    },
    Row {
        check: offer_on_request,
        task: UpkeepTask {
            id: "dns-cache",
            name: "Addresses of names that this computer remembers",
            changes: "Forgets the addresses that macOS remembers. It asks for each of them again",
            why: "Only useful when a name leads to the wrong address, after the address of a server changed",
            source: "https://support.apple.com/en-us/101481",
            needs_administrator: true,
            action: UpkeepAction::Report {
                shows_more: "scutil --dns",
            },
            later: Some("Runs killall -HUP mDNSResponder"),
            ..REPORT
        },
    },
    Row {
        check: offer_on_request,
        task: UpkeepTask {
            id: "spotlight-index",
            name: "Index of Spotlight",
            why: "When Spotlight does not find what is there, Apple describes how to build a part of its index again",
            source: "https://support.apple.com/en-us/102321",
            action: UpkeepAction::Report {
                shows_more: "mdutil -s /",
            },
            ..REPORT
        },
    },
    Row {
        check: offer_on_request,
        task: UpkeepTask {
            id: "disk-structure",
            name: "Structure of the disk",
            why: "An error in the structure of a disk can make files unreadable. The command looks for errors and can hold up the computer for minutes, so Deepwash does not start it",
            source: "https://keith.github.io/xcode-man-pages/diskutil.8.html",
            action: UpkeepAction::Report {
                shows_more: "diskutil verifyVolume /",
            },
            ..REPORT
        },
    },
];
