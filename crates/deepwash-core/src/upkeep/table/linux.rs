use crate::safety::System;
use crate::upkeep::checks::linux::{
    autostart, command_links, configuration_files, desktop_entries, dns, fonts, mime_types,
    packages, services, trim,
};
use crate::upkeep::task::{Row, UpkeepAction, UpkeepTask};

const NO_CHANGE: &str = "Nothing. This is a report";

const REPORT: UpkeepTask = UpkeepTask {
    id: "",
    name: "",
    system: System::Linux,
    changes: NO_CHANGE,
    why: "",
    source: "",
    needs_administrator: false,
    action: UpkeepAction::Report { shows_more: "" },
    later: None,
};

const REBUILD_MIME_TYPES: &str = "Runs update-mime-database on each folder that is named";
const REBUILD_DESKTOP_ENTRIES: &str = "Runs update-desktop-database on each folder that is named";
const MIME_TYPES_WHY: &str = "Programs read the file types from files that are made from the folder packages. A type that was added since then is not recognised";
const DESKTOP_ENTRIES_WHY: &str = "An application that is missing from this list is not offered when you open a file of a type that it can read";
const MIME_TYPES_SOURCE: &str =
    "https://manpages.debian.org/unstable/shared-mime-info/update-mime-database.1.en.html";
const DESKTOP_ENTRIES_SOURCE: &str =
    "https://manpages.debian.org/unstable/desktop-file-utils/update-desktop-database.1.en.html";

pub(super) const ROWS: &[Row] = &[
    Row {
        check: services::check_system,
        task: UpkeepTask {
            id: "failed-services",
            name: "Services of the system that failed",
            why: "A service that failed is not running, so what it does for this computer is not done",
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
            name: "Your own services that failed",
            why: "A service that failed is not running, so what it does for your session is not done",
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
            why: "The desktop is told to start a program at each login, and the program is not there",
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
            name: "Packages that no other package needs any more (apt)",
            why: "They were installed for another package only. They take space and are still updated",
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
            name: "Packages that no other package needs any more (pacman)",
            why: "They were installed for another package only. They take space and are still updated",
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
            name: "Settings of packages that wait for your decision",
            why: "An update kept your version of a settings file and put the new one beside it. The program does not use the new settings until you compare the two",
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
            name: "Commands that lead to a file that is gone",
            why: "The command is a link, and the file behind it is not there, so the command cannot start",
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
            name: "Free blocks that the drive does not know",
            why: "Nothing tells the drive which blocks the filesystem no longer uses. The manual of fstrim calls once a week enough for most computers",
            source: "https://man7.org/linux/man-pages/man8/fstrim.8.html",
            action: UpkeepAction::Report {
                shows_more: "systemctl status fstrim.timer",
            },
            ..REPORT
        },
    },
    Row {
        check: dns::check,
        task: UpkeepTask {
            id: "dns-cache",
            name: "Addresses of names that this computer remembers",
            changes: "Forgets the addresses that systemd-resolved remembers. It asks for each of them again",
            why: "Only useful when a name leads to the wrong address, after the address of a server changed",
            source: "https://www.freedesktop.org/software/systemd/man/latest/resolvectl.html",
            needs_administrator: true,
            action: UpkeepAction::Report {
                shows_more: "resolvectl statistics",
            },
            later: Some("Runs resolvectl flush-caches"),
            ..REPORT
        },
    },
    Row {
        check: fonts::check,
        task: UpkeepTask {
            id: "font-cache",
            name: "List of the installed fonts",
            changes: "Writes the cache of fontconfig in your home again. No font changes",
            why: "A folder of fonts changed after this list was written. Until it is written again, programs read the changed folder themselves",
            source: "https://manpages.debian.org/unstable/fontconfig/fc-cache.1.en.html",
            action: UpkeepAction::Report {
                shows_more: "fc-list",
            },
            later: Some("Runs fc-cache -f"),
            ..REPORT
        },
    },
    Row {
        check: mime_types::check_user,
        task: UpkeepTask {
            id: "file-types",
            name: "File types that you added",
            changes: "Writes the files again that are made from ~/.local/share/mime/packages",
            why: MIME_TYPES_WHY,
            source: MIME_TYPES_SOURCE,
            action: UpkeepAction::Report {
                shows_more: "ls -l ~/.local/share/mime ~/.local/share/mime/packages",
            },
            later: Some(REBUILD_MIME_TYPES),
            ..REPORT
        },
    },
    Row {
        check: mime_types::check_system,
        task: UpkeepTask {
            id: "file-types-of-the-system",
            name: "File types of the system",
            changes: "Writes the files again that are made from /usr/share/mime/packages",
            why: MIME_TYPES_WHY,
            source: MIME_TYPES_SOURCE,
            needs_administrator: true,
            action: UpkeepAction::Report {
                shows_more: "ls -l /usr/share/mime /usr/share/mime/packages",
            },
            later: Some(REBUILD_MIME_TYPES),
            ..REPORT
        },
    },
    Row {
        check: desktop_entries::check_user,
        task: UpkeepTask {
            id: "applications-for-file-types",
            name: "Which of your applications opens which file",
            changes: "Writes mimeinfo.cache again in ~/.local/share/applications",
            why: DESKTOP_ENTRIES_WHY,
            source: DESKTOP_ENTRIES_SOURCE,
            action: UpkeepAction::Report {
                shows_more: "cat ~/.local/share/applications/mimeinfo.cache",
            },
            later: Some(REBUILD_DESKTOP_ENTRIES),
            ..REPORT
        },
    },
    Row {
        check: desktop_entries::check_system,
        task: UpkeepTask {
            id: "applications-for-file-types-of-the-system",
            name: "Which application of the system opens which file",
            changes: "Writes mimeinfo.cache again in /usr/share/applications",
            why: DESKTOP_ENTRIES_WHY,
            source: DESKTOP_ENTRIES_SOURCE,
            needs_administrator: true,
            action: UpkeepAction::Report {
                shows_more: "cat /usr/share/applications/mimeinfo.cache",
            },
            later: Some(REBUILD_DESKTOP_ENTRIES),
            ..REPORT
        },
    },
];
