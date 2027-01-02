use std::time::Duration;

use super::row::{Emptied, OwnerQuestion, OwnerRow, Reading};
use crate::model::OwnerCommand;
use crate::safety::System;

const USUAL_TIME: Duration = Duration::from_secs(300);
const TIME_WITH_A_LOCK: Duration = Duration::from_secs(600);
const LONG_TIME: Duration = Duration::from_secs(1_800);

const NO_ROW: OwnerRow = OwnerRow {
    command: OwnerCommand::AptClean,
    system: System::Linux,
    program: "",
    variables: &[],
    arguments: &[],
    needs_administrator: false,
    empties: Emptied::Part(""),
    also_changes: &[],
    question: None,
    kept_variables: &[],
    longest_time: USUAL_TIME,
    source: "",
};

const UV: OwnerRow = OwnerRow {
    command: OwnerCommand::UvCacheClean,
    program: "uv",
    arguments: &["cache", "clean", "--cache-dir", "{place}"],
    empties: Emptied::Whole("~/.cache/uv"),
    longest_time: TIME_WITH_A_LOCK,
    source: "https://docs.astral.sh/uv/reference/cli/",
    ..NO_ROW
};

const PNPM: OwnerRow = OwnerRow {
    command: OwnerCommand::PnpmStorePrune,
    program: "pnpm",
    arguments: &["--config.store-dir={place}", "store", "prune"],
    empties: Emptied::Part("~/.local/share/pnpm/store"),
    also_changes: &["~/.cache/pnpm", "~/.local/share/pnpm/package-manager-store"],
    longest_time: TIME_WITH_A_LOCK,
    source: "https://pnpm.io/cli/store",
    ..NO_ROW
};

const CONDA: OwnerRow = OwnerRow {
    command: OwnerCommand::CondaClean,
    program: "conda",
    variables: &[("CONDA_PKGS_DIRS", "{place}")],
    arguments: &["clean", "--tarballs", "--index-cache", "--yes"],
    empties: Emptied::Part("{prefix}/pkgs"),
    source: "https://docs.conda.io/projects/conda/en/stable/commands/clean.html",
    ..NO_ROW
};

const BREW: OwnerRow = OwnerRow {
    command: OwnerCommand::BrewCleanup,
    program: "brew",
    arguments: &["cleanup"],
    empties: Emptied::Part("~/.cache/Homebrew"),
    also_changes: &["{prefix}/Cellar", "{prefix}/Caskroom"],
    kept_variables: &[
        "HOMEBREW_CLEANUP_MAX_AGE_DAYS",
        "HOMEBREW_NO_CLEANUP_FORMULAE",
    ],
    longest_time: TIME_WITH_A_LOCK,
    source: "https://docs.brew.sh/Manpage",
    ..NO_ROW
};

const NIX: OwnerRow = OwnerRow {
    command: OwnerCommand::NixGarbage,
    program: "nix-collect-garbage",
    empties: Emptied::Part("/nix/store"),
    longest_time: LONG_TIME,
    source: "https://nix.dev/manual/nix/2.35/command-ref/nix-collect-garbage",
    ..NO_ROW
};

const FLATPAK: OwnerRow = OwnerRow {
    command: OwnerCommand::FlatpakUnused,
    program: "flatpak",
    arguments: &["uninstall", "--unused", "--noninteractive", "--system"],
    needs_administrator: true,
    empties: Emptied::Part("/var/lib/flatpak"),
    longest_time: TIME_WITH_A_LOCK,
    source: "https://docs.flatpak.org/en/latest/flatpak-command-reference.html",
    ..NO_ROW
};

pub(super) const TABLE: &[OwnerRow] = &[
    OwnerRow {
        command: OwnerCommand::AptClean,
        program: "apt-get",
        arguments: &["-o", "Dir::Cache::Archives={place}", "clean"],
        needs_administrator: true,
        empties: Emptied::Whole("/var/cache/apt/archives"),
        source: "https://manpages.debian.org/unstable/apt/apt-get.8.en.html",
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::DnfClean,
        program: "dnf5",
        arguments: &["clean", "all"],
        needs_administrator: true,
        empties: Emptied::Whole("/var/cache/libdnf5"),
        source: "https://dnf5.readthedocs.io/en/latest/commands/clean.8.html",
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::ZypperClean,
        program: "zypper",
        arguments: &["--non-interactive", "--pkg-cache-dir", "{place}", "clean"],
        needs_administrator: true,
        empties: Emptied::Whole("/var/cache/zypp/packages"),
        source: "https://raw.githubusercontent.com/openSUSE/zypper/master/doc/zypper.8.txt",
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
        }),
        source: "https://man.archlinux.org/man/paccache.8.en",
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::ApkCacheClean,
        program: "apk",
        arguments: &["cache", "clean"],
        needs_administrator: true,
        empties: Emptied::Part("/etc/apk/cache"),
        source: "https://man.archlinux.org/man/extra/apk-tools/apk-cache.8.en",
        ..NO_ROW
    },
    OwnerRow {
        command: OwnerCommand::JournalVacuum,
        program: "journalctl",
        arguments: &["--vacuum-time=14days"],
        needs_administrator: true,
        empties: Emptied::Part("/var/log/journal"),
        source: "https://www.freedesktop.org/software/systemd/man/latest/journalctl.html",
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
        }),
        source: "https://manpages.debian.org/unstable/snapd/snap.8.en.html",
        ..NO_ROW
    },
    FLATPAK,
    OwnerRow {
        command: OwnerCommand::FlatpakUnusedOfTheUser,
        arguments: &["uninstall", "--unused", "--noninteractive", "--user"],
        needs_administrator: false,
        empties: Emptied::Part("~/.local/share/flatpak"),
        ..FLATPAK
    },
    OwnerRow {
        command: OwnerCommand::RpmOstreeClean,
        program: "rpm-ostree",
        arguments: &["cleanup", "--repomd"],
        needs_administrator: true,
        empties: Emptied::Whole("/var/cache/rpm-ostree"),
        source: "https://www.mankier.com/1/rpm-ostree",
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
    CONDA,
    OwnerRow {
        system: System::MacOs,
        ..CONDA
    },
    OwnerRow {
        system: System::Windows,
        ..CONDA
    },
    BREW,
    OwnerRow {
        system: System::MacOs,
        empties: Emptied::Part("~/Library/Caches/Homebrew"),
        ..BREW
    },
    OwnerRow {
        command: OwnerCommand::ComponentStore,
        system: System::Windows,
        program: "Dism",
        arguments: &["/Online", "/Cleanup-Image", "/StartComponentCleanup"],
        needs_administrator: true,
        empties: Emptied::Part("%SystemRoot%/WinSxS"),
        longest_time: LONG_TIME,
        source: "https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/clean-up-the-winsxs-folder?view=windows-11",
        ..NO_ROW
    },
];

pub fn find_row(command: OwnerCommand, system: System) -> Option<&'static OwnerRow> {
    let mut rows = TABLE.iter();
    rows.find(|row| row.command == command && row.system == system)
}
