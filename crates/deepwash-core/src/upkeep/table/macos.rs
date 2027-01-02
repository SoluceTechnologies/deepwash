use crate::model::OwnerCommand;
use crate::safety::System;
use crate::upkeep::checks::macos::{launch_agents, preferences};
use crate::upkeep::checks::offer_on_request;
use crate::upkeep::task::{Row, UpkeepAction, UpkeepTask};

const REPORT: UpkeepTask = UpkeepTask {
    id: "",
    name: "",
    system: System::MacOs,
    why: "",
    source: "",
    action: UpkeepAction::Report { shows_more: "" },
};

pub(super) const ROWS: &[Row] = &[
    Row {
        check: offer_on_request,
        task: UpkeepTask {
            id: "dns-cache",
            name: "Forget stored addresses of web sites",
            why: "Only useful when a site does not open, or opens the wrong page, since its address changed",
            source: "https://support.apple.com/en-us/101481",
            action: UpkeepAction::Command {
                command: OwnerCommand::ForgetNames,
                changes: "The computer asks again for the address of each site that you open",
            },
            ..REPORT
        },
    },
    Row {
        check: launch_agents::check,
        task: UpkeepTask {
            id: "broken-launch-agents",
            name: "Background programs that are gone",
            why: "macOS is told to start a program in the background that is not there any more",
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
            why: "An application cannot read its own settings from such a file",
            source: "https://keith.github.io/xcode-man-pages/plutil.1.html",
            action: UpkeepAction::Report {
                shows_more: "plutil -lint -s ~/Library/Preferences/*.plist",
            },
            ..REPORT
        },
    },
];
