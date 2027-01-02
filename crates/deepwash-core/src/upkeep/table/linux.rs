use crate::model::OwnerCommand;
use crate::safety::System;
use crate::upkeep::checks::linux::{
    autostart, command_links, configuration_files, desktop_entries, dns, mime_types, packages,
    services, trim,
};
use crate::upkeep::task::{Row, UpkeepAction, UpkeepTask};

const REPORT: UpkeepTask = UpkeepTask {
    id: "",
    name: "",
    system: System::Linux,
    why: "",
    source: "",
    action: UpkeepAction::Report { shows_more: "" },
};

pub(super) const ROWS: &[Row] = &[
    Row {
        check: mime_types::check,
        task: UpkeepTask {
            id: "file-types",
            name: "Renew the list of file types",
            why: "A file type was added. Programs do not know it before this list is written again",
            source: "https://manpages.debian.org/unstable/shared-mime-info/update-mime-database.1.en.html",
            action: UpkeepAction::Command {
                command: OwnerCommand::UpdateFileTypes,
                changes: "Writes the files of ~/.local/share/mime again, from the types that you or your programs added there. It deletes each .xml file below that folder that none of them explains",
            },
            ..REPORT
        },
    },
    Row {
        check: desktop_entries::check,
        task: UpkeepTask {
            id: "applications-for-file-types",
            name: "Renew the list of apps for file types",
            why: "An application that is not in this list is not offered when you open a file that it can read",
            source: "https://manpages.debian.org/unstable/desktop-file-utils/update-desktop-database.1.en.html",
            action: UpkeepAction::Command {
                command: OwnerCommand::UpdateApplicationsOfFileTypes,
                changes: "Writes the file mimeinfo.cache again in ~/.local/share/applications. Your default applications stay as they are",
            },
            ..REPORT
        },
    },
    Row {
        check: dns::check,
        task: UpkeepTask {
            id: "dns-cache",
            name: "Forget stored addresses of web sites",
            why: "Only useful when a site does not open, or opens the wrong page, since its address changed",
            source: "https://www.freedesktop.org/software/systemd/man/latest/resolvectl.html",
            action: UpkeepAction::Command {
                command: OwnerCommand::ForgetNames,
                changes: "The computer asks again for the address of each site that you open",
            },
            ..REPORT
        },
    },
    Row {
        check: services::check_system,
        task: UpkeepTask {
            id: "failed-services",
            name: "Background services that failed",
            why: "A background service works for the whole computer, such as the one for printing. One that failed does not do its work",
            source: "https://www.freedesktop.org/software/systemd/man/latest/systemctl.html",
            action: UpkeepAction::Report {
                shows_more: "systemctl list-units --failed",
            },
            ..REPORT
        },
    },
    Row {
        check: services::check_user,
        task: UpkeepTask {
            id: "failed-user-services",
            name: "Your background services that failed",
            why: "Such a service works for you alone. One that failed does not do its work",
            source: "https://www.freedesktop.org/software/systemd/man/latest/systemctl.html",
            action: UpkeepAction::Report {
                shows_more: "systemctl --user list-units --failed",
            },
            ..REPORT
        },
    },
    Row {
        check: autostart::check,
        task: UpkeepTask {
            id: "broken-autostart",
            name: "Programs to start at login that are gone",
            why: "At each login, the desktop is told to start a program that is not there any more",
            source: "https://specifications.freedesktop.org/autostart/latest/",
            action: UpkeepAction::Report {
                shows_more: "ls ~/.config/autostart /etc/xdg/autostart",
            },
            ..REPORT
        },
    },
    Row {
        check: packages::check_apt,
        task: UpkeepTask {
            id: "unneeded-packages-apt",
            name: "Packages that nothing needs any more",
            why: "They came along with another package, and no package needs them now. They take space and are still updated",
            source: "https://manpages.debian.org/unstable/apt/apt-get.8.en.html",
            action: UpkeepAction::Report {
                shows_more: "apt-get --simulate autoremove",
            },
            ..REPORT
        },
    },
    Row {
        check: packages::check_pacman,
        task: UpkeepTask {
            id: "unneeded-packages-pacman",
            name: "Packages that nothing needs any more",
            why: "They came along with another package, and no package needs them now. They take space and are still updated",
            source: "https://man.archlinux.org/man/pacman.8.en",
            action: UpkeepAction::Report {
                shows_more: "pacman --query --deps --unrequired",
            },
            ..REPORT
        },
    },
    Row {
        check: configuration_files::check,
        task: UpkeepTask {
            id: "waiting-configuration-files",
            name: "New settings that wait for your decision",
            why: "An update brought new settings for a program and kept yours. The new ones stand beside yours, and the program does not use them until you compare the two",
            source: "https://manpages.debian.org/unstable/dpkg/dpkg.1.en.html",
            action: UpkeepAction::Report {
                shows_more: "find /etc -name '*.pacnew' -o -name '*.rpmnew' -o -name '*.dpkg-dist' -o -name '*.ucf-dist'",
            },
            ..REPORT
        },
    },
    Row {
        check: command_links::check,
        task: UpkeepTask {
            id: "broken-command-links",
            name: "Commands whose file is gone",
            why: "Typing such a command fails, because the file behind it is not there",
            source: "https://man7.org/linux/man-pages/man7/symlink.7.html",
            action: UpkeepAction::Report {
                shows_more: "find ~/.local/bin /usr/local/bin /usr/local/sbin -xtype l",
            },
            ..REPORT
        },
    },
    Row {
        check: trim::check,
        task: UpkeepTask {
            id: "trim",
            name: "Free space the drive does not know",
            why: "A solid-state drive keeps the contents of deleted files until it is told that their space is free. Once a week is enough for most computers",
            source: "https://man7.org/linux/man-pages/man8/fstrim.8.html",
            action: UpkeepAction::Report {
                shows_more: "systemctl status fstrim.timer",
            },
            ..REPORT
        },
    },
];
