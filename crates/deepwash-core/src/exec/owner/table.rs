use std::time::Duration;

use super::entries::{SYSTEM_CACHES, WINDOWS_TEMP};
use super::removals::REMOVALS;
use super::row::{AskedAgain, Emptied, OwnerQuestion, OwnerRow, Reading};
use super::table_of_tasks::ROWS_OF_TASKS;
use crate::model::OwnerCommand;
use crate::safety::System;

const USUAL_TIME: Duration = Duration::from_secs(300);
pub(super) const TIME_WITH_A_LOCK: Duration = Duration::from_secs(600);
pub(super) const LONG_TIME: Duration = Duration::from_secs(1_800);

pub(super) const NO_ROW: OwnerRow = OwnerRow {
    command: OwnerCommand::AptClean,
    system: System::Linux,
    program: "",
    variables: &[],
    arguments: &[],
    needs_administrator: false,
    is_part_of_the_system: false,
    empties: Emptied::Part(""),
    moved_by: &[],
    also_changes: &[],
    question: None,
    kept_variables: &[],
    codes_when_nothing_is_left: &[],
    longest_time: USUAL_TIME,
    sources: &[],
};

pub(super) const NO_QUESTION: OwnerQuestion = OwnerQuestion {
    arguments: &[],
    ends_with_the_command: false,
    asked_again: AskedAgain::ByTheGuardOnly,
    answers_in_a_file: None,
    settings: None,
    reading: Reading::OldPackages,
};

const UV: OwnerRow = OwnerRow {
    command: OwnerCommand::UvCacheClean,
    program: "uv",
    arguments: &["cache", "clean", "--cache-dir", "{place}"],
    empties: Emptied::Whole("~/.cache/uv"),
    moved_by: &["UV_CACHE_DIR", "XDG_CACHE_HOME"],
    longest_time: TIME_WITH_A_LOCK,
    sources: &["https://docs.astral.sh/uv/reference/cli/"],
    ..NO_ROW
};

const PNPM: OwnerRow = OwnerRow {
    command: OwnerCommand::PnpmStorePrune,
    program: "pnpm",
    arguments: &["--config.store-dir={place}", "store", "prune"],
    empties: Emptied::Part("~/.local/share/pnpm/store"),
    moved_by: &[
        "PNPM_HOME",
        "XDG_DATA_HOME",
        "npm_config_store_dir",
        "pnpm_config_store_dir",
    ],
    also_changes: &["~/.cache/pnpm", "~/.local/share/pnpm/package-manager-store"],
    longest_time: TIME_WITH_A_LOCK,
    sources: &["https://pnpm.io/cli/store"],
    ..NO_ROW
};

const NIX: OwnerRow = OwnerRow {
    command: OwnerCommand::NixGarbage,
    program: "nix-collect-garbage",
    empties: Emptied::Part("/nix/store"),
    kept_variables: &["NIX_CONFIG", "NIX_USER_CONF_FILES", "XDG_CONFIG_HOME"],
    longest_time: LONG_TIME,
    sources: &["https://nix.dev/manual/nix/2.35/command-ref/nix-collect-garbage"],
    ..NO_ROW
};

const FLATPAK: OwnerRow = OwnerRow {
    command: OwnerCommand::FlatpakUnused,
    program: "flatpak",
    arguments: &["uninstall", "--unused", "--noninteractive", "--system"],
    needs_administrator: true,
    empties: Emptied::Part("/var/lib/flatpak"),
    longest_time: TIME_WITH_A_LOCK,
    sources: &["https://docs.flatpak.org/en/latest/flatpak-command-reference.html"],
    ..NO_ROW
};

pub(super) const TABLE: &[OwnerRow] = &[
    OwnerRow {
        command: OwnerCommand::AptClean,
        program: "apt-get",
        arguments: &["-o", "Dir::Cache::Archives={place}", "clean"],
        needs_administrator: true,
        empties: Emptied::Whole("/var/cache/apt/archives"),
        sources: &["https://manpages.debian.org/unstable/apt/apt-get.8.en.html"],
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::DnfClean,
        program: "dnf5",
        arguments: &["--setopt=system_cachedir={place}", "clean", "all"],
        needs_administrator: true,
        empties: Emptied::Whole("/var/cache/libdnf5"),
        sources: &[
            "https://dnf5.readthedocs.io/en/latest/commands/clean.8.html",
            "https://dnf5.readthedocs.io/en/latest/dnf5.8.html",
        ],
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::ZypperClean,
        program: "zypper",
        arguments: &["--non-interactive", "--pkg-cache-dir", "{place}", "clean"],
        needs_administrator: true,
        empties: Emptied::Whole("/var/cache/zypp/packages"),
        sources: &["https://raw.githubusercontent.com/openSUSE/zypper/master/doc/zypper.8.txt"],
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::PacmanCache,
        program: "paccache",
        arguments: &["--remove", "--nocolor", "--cachedir", "{place}"],
        needs_administrator: true,
        empties: Emptied::Part("/var/cache/pacman/pkg"),
        question: Some(OwnerQuestion {
            arguments: &[
                "--dryrun",
                "--verbose",
                "--nocolor",
                "--cachedir",
                "{place}",
            ],
            reading: Reading::OldPackages,
            ..NO_QUESTION
        }),
        sources: &["https://man.archlinux.org/man/paccache.8.en"],
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::ApkCacheClean,
        program: "apk",
        arguments: &["--cache-dir", "{place}", "cache", "clean"],
        needs_administrator: true,
        empties: Emptied::Part("/var/cache/apk"),
        sources: &[
            "https://man.archlinux.org/man/extra/apk-tools/apk-cache.8.en",
            "https://man.archlinux.org/man/extra/apk-tools/apk.8.en",
        ],
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::JournalVacuum,
        program: "journalctl",
        arguments: &["--vacuum-time=14days"],
        needs_administrator: true,
        empties: Emptied::Part("/var/log/journal"),
        also_changes: &["/run/log/journal"],
        sources: &["https://www.freedesktop.org/software/systemd/man/latest/journalctl.html"],
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::SnapOldRevisions,
        program: "snap",
        arguments: &["remove", "--revision={1}", "{0}"],
        needs_administrator: true,
        empties: Emptied::Whole("/var/lib/snapd/snaps/{0}_{1}.snap"),
        also_changes: &["/var/snap/{0}/{1}", "~/snap/{0}/{1}"],
        question: Some(OwnerQuestion {
            arguments: &["list", "--all", "--color=never", "--unicode=never"],
            reading: Reading::OldSnapRevisions,
            ..NO_QUESTION
        }),
        sources: &["https://manpages.debian.org/unstable/snapd/snap.8.en.html"],
        ..NO_ROW
    },
    FLATPAK,
    OwnerRow {
        command: OwnerCommand::FlatpakUnusedOfTheUser,
        variables: &[("FLATPAK_USER_DIR", "{place}")],
        arguments: &["uninstall", "--unused", "--noninteractive", "--user"],
        needs_administrator: false,
        empties: Emptied::Part("~/.local/share/flatpak"),
        moved_by: &["FLATPAK_USER_DIR", "XDG_DATA_HOME"],
        ..FLATPAK
    },
    OwnerRow {
        command: OwnerCommand::RpmOstreeClean,
        program: "rpm-ostree",
        arguments: &["cleanup", "--repomd"],
        needs_administrator: true,
        empties: Emptied::Whole("/var/cache/rpm-ostree"),
        sources: &["https://www.mankier.com/1/rpm-ostree"],
        ..NO_ROW
    },
    NIX,
    OwnerRow {
        system: System::MacOs,
        ..NIX
    },
    UV,
    OwnerRow {
        system: System::MacOs,
        ..UV
    },
    OwnerRow {
        system: System::Windows,
        empties: Emptied::Whole("%LOCALAPPDATA%/uv/cache"),
        ..UV
    },
    PNPM,
    OwnerRow {
        system: System::MacOs,
        empties: Emptied::Part("~/Library/pnpm/store"),
        also_changes: &[
            "~/Library/Caches/pnpm",
            "~/Library/pnpm/package-manager-store",
        ],
        ..PNPM
    },
    OwnerRow {
        system: System::Windows,
        empties: Emptied::Part("%LOCALAPPDATA%/pnpm/store"),
        also_changes: &[
            "%LOCALAPPDATA%/pnpm-cache",
            "%LOCALAPPDATA%/pnpm/package-manager-store",
        ],
        ..PNPM
    },
    OwnerRow {
        command: OwnerCommand::ComponentStore,
        system: System::Windows,
        program: "Dism",
        arguments: &["/Online", "/Cleanup-Image", "/StartComponentCleanup"],
        needs_administrator: true,
        empties: Emptied::Part("%SystemRoot%/WinSxS"),
        longest_time: LONG_TIME,
        sources: &[
            "https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/clean-up-the-winsxs-folder?view=windows-11",
        ],
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::RecycleBin,
        system: System::Windows,
        empties: Emptied::Part("%SystemDrive%/$Recycle.Bin"),
        sources: &[
            "https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shemptyrecyclebinw",
            "https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shqueryrecyclebinw",
        ],
        ..NO_ROW
    },
    SYSTEM_CACHES,
    WINDOWS_TEMP,
];

pub(super) fn list_rows() -> impl Iterator<Item = &'static OwnerRow> {
    TABLE.iter().chain(ROWS_OF_TASKS)
}

pub fn find_row_here(command: OwnerCommand) -> Option<&'static OwnerRow> {
    let row = find_row(command, System::CURRENT);
    #[cfg(test)]
    let row = row.or_else(|| find_row(command, System::MacOs));
    row
}

pub fn find_row(command: OwnerCommand, system: System) -> Option<&'static OwnerRow> {
    list_rows()
        .chain(REMOVALS)
        .find(|row| row.command == command && row.system == system)
}
