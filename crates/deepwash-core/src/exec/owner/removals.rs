use std::time::Duration;

use super::row::{AskedAgain, Emptied, OwnerQuestion, OwnerRow, Reading, RemovalForm};
use super::table::{LONG_TIME, NO_QUESTION, NO_ROW};
use crate::model::OwnerCommand;
use crate::safety::System;

const MANUAL_OF_FLATPAK: &str =
    "https://docs.flatpak.org/en/latest/flatpak-command-reference.html#flatpak-uninstall";
const SOURCE_OF_FLATPAK: &str =
    "https://github.com/flatpak/flatpak/blob/main/common/flatpak-transaction.c";

const NOTHING_EMPTIED: OwnerRow = OwnerRow {
    empties: Emptied::Nothing,
    longest_time: LONG_TIME,
    ..NO_ROW
};

const TIME_WITH_A_PERSON: Duration = Duration::from_secs(3_600);
const NO_SUCH_PROCESS: i32 = 3;
const STILL_ENDING: i32 = 36;
const NO_SUCH_SERVICE: i32 = 113;

pub(super) const REMOVALS: &[OwnerRow] = &[
    OwnerRow {
        command: OwnerCommand::AptRemove,
        program: "apt-get",
        arguments: &[
            "--assume-yes",
            "--no-download",
            "--option=Dir::Etc::SourceList=/dev/null",
            "--option=Dir::Etc::SourceParts=/dev/null",
            "--option=Dir::Cache::pkgcache=",
            "--option=Dir::Cache::srcpkgcache=",
            "--option=DPkg::Lock::Timeout=0",
            "--option=APT::Solver=internal",
            "--option=APT::Planner=internal",
            "--option=APT::Get::AutomaticRemove=false",
            "--option=APT::Get::Purge=false",
            "--option=APT::Get::allow-remove-essential=false",
            "--option=APT::Get::allow-change-held-packages=false",
            "--option=APT::Get::allow-downgrades=false",
            "--option=APT::Cmd::Pattern-Only=true",
            "remove",
            "--",
            "{0}",
        ],
        needs_administrator: true,
        question: Some(OwnerQuestion {
            arguments: &[
                "--option=Dir::Log::Planner=/dev/null",
                "--option=Dir::Log::Solver=/dev/null",
                "--option=Debug::NoLocking=true",
                "--simulate",
            ],
            ends_with_the_command: true,
            asked_again: AskedAgain::WithTheRightsOfTheCommand,
            reading: Reading::Removal(RemovalForm::Apt),
            ..NO_QUESTION
        }),
        sources: &[
            "https://manpages.debian.org/unstable/apt/apt-get.8.en.html",
            "https://manpages.debian.org/unstable/apt/apt.conf.5.en.html",
            "https://salsa.debian.org/apt-team/apt/-/blob/main/doc/examples/configure-index",
            "https://salsa.debian.org/apt-team/apt/-/blob/main/apt-pkg/cacheset.cc",
        ],
        ..NOTHING_EMPTIED
    },
    OwnerRow {
        command: OwnerCommand::DnfRemove,
        program: "dnf5",
        arguments: &[
            "--setopt=clean_requirements_on_remove=False",
            "--disable-repo=*",
            "--assumeyes",
            "remove",
            "{0}",
        ],
        needs_administrator: true,
        question: Some(OwnerQuestion {
            arguments: &[
                "--setopt=logdir={private}/log",
                "--setopt=cachedir={private}/cache",
                "--setopt=system_cachedir={private}/cache",
                "--setopt=tsflags=test",
                "--no-plugins",
                "--setopt=clean_requirements_on_remove=False",
                "--assumeyes",
                "remove",
                "--store={private}",
                "{0}",
            ],
            answers_in_a_file: Some("transaction.json"),
            settings: Some("etc/dnf"),
            reading: Reading::Removal(RemovalForm::Dnf),
            ..NO_QUESTION
        }),
        sources: &[
            "https://dnf5.readthedocs.io/en/latest/commands/remove.8.html",
            "https://dnf5.readthedocs.io/en/latest/dnf5.conf.5.html",
            "https://github.com/rpm-software-management/dnf5/blob/main/libdnf5/transaction/transaction_sr.cpp",
        ],
        ..NOTHING_EMPTIED
    },
    OwnerRow {
        command: OwnerCommand::ZypperRemove,
        program: "zypper",
        arguments: &[
            "--non-interactive",
            "--disable-repositories",
            "remove",
            "--no-clean-deps",
            "--name",
            "{0}",
        ],
        needs_administrator: true,
        question: Some(OwnerQuestion {
            arguments: &[
                "--xmlout",
                "--non-interactive",
                "--disable-repositories",
                "remove",
                "--dry-run",
                "--no-clean-deps",
                "--name",
                "{0}",
            ],
            asked_again: AskedAgain::InPlaceOfRpm,
            reading: Reading::Removal(RemovalForm::Zypper),
            ..NO_QUESTION
        }),
        sources: &[
            "https://raw.githubusercontent.com/openSUSE/zypper/master/doc/zypper.8.txt",
            "https://github.com/openSUSE/zypper/blob/master/src/Summary.cc",
            "https://github.com/openSUSE/zypper/blob/master/src/commands/conditions.cc",
            "https://man7.org/linux/man-pages/man8/rpm.8.html",
            "https://github.com/rpm-software-management/rpm/blob/master/lib/rpmprob.cc",
        ],
        ..NOTHING_EMPTIED
    },
    OwnerRow {
        command: OwnerCommand::PacmanRemove,
        program: "pacman",
        arguments: &["--remove", "--noconfirm", "--", "{0}"],
        needs_administrator: true,
        question: Some(OwnerQuestion {
            arguments: &["--remove", "--print", "--print-format=%n %v", "--", "{0}"],
            reading: Reading::Removal(RemovalForm::Pacman),
            ..NO_QUESTION
        }),
        sources: &[
            "https://man.archlinux.org/man/pacman.8.en",
            "https://gitlab.archlinux.org/pacman/pacman/-/blob/master/src/pacman/remove.c",
        ],
        ..NOTHING_EMPTIED
    },
    OwnerRow {
        command: OwnerCommand::SnapRemove,
        program: "snap",
        arguments: &["remove", "{0}"],
        needs_administrator: true,
        also_changes: &["/var/snap/{0}", "~/snap/{0}"],
        question: Some(OwnerQuestion {
            arguments: &["list", "--all", "--color=never", "--unicode=never"],
            reading: Reading::Removal(RemovalForm::Snap),
            ..NO_QUESTION
        }),
        sources: &[
            "https://manpages.debian.org/unstable/snapd/snap.8.en.html",
            "https://github.com/canonical/snapd/blob/master/overlord/snapstate/backend/snapdata.go",
        ],
        ..NOTHING_EMPTIED
    },
    OwnerRow {
        command: OwnerCommand::FlatpakUninstall,
        program: "flatpak",
        arguments: &[
            "uninstall",
            "--noninteractive",
            "--no-related",
            "--system",
            "app/{0}",
        ],
        needs_administrator: true,
        sources: &[MANUAL_OF_FLATPAK, SOURCE_OF_FLATPAK],
        ..NOTHING_EMPTIED
    },
    OwnerRow {
        command: OwnerCommand::FlatpakUninstallOfTheUser,
        program: "flatpak",
        variables: &[("FLATPAK_USER_DIR", "{1}")],
        arguments: &[
            "uninstall",
            "--noninteractive",
            "--no-related",
            "--user",
            "app/{0}",
        ],
        sources: &[MANUAL_OF_FLATPAK, SOURCE_OF_FLATPAK],
        ..NOTHING_EMPTIED
    },
    OwnerRow {
        command: OwnerCommand::LaunchctlBootout,
        system: System::MacOs,
        program: "launchctl",
        arguments: &["bootout", "{0}"],
        codes_when_nothing_is_left: &[NO_SUCH_PROCESS, STILL_ENDING, NO_SUCH_SERVICE],
        sources: &["launchctl(1)", "launchctl error CODE", "errno(2)"],
        ..NOTHING_EMPTIED
    },
    OwnerRow {
        command: OwnerCommand::RegisteredUninstaller,
        system: System::Windows,
        longest_time: TIME_WITH_A_PERSON,
        sources: &[
            "https://learn.microsoft.com/en-us/windows/win32/msi/uninstall-registry-key",
            "https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecuteexw",
        ],
        ..NOTHING_EMPTIED
    },
    OwnerRow {
        command: OwnerCommand::MsiRemove,
        system: System::Windows,
        arguments: &["/x", "{1}", "/passive", "/norestart"],
        longest_time: TIME_WITH_A_PERSON,
        sources: &[
            "https://learn.microsoft.com/en-us/windows/win32/msi/standard-installer-command-line-options",
            "https://learn.microsoft.com/en-us/windows/win32/msi/error-codes",
        ],
        ..NOTHING_EMPTIED
    },
    OwnerRow {
        command: OwnerCommand::StoreRemove,
        system: System::Windows,
        sources: &[
            "https://learn.microsoft.com/en-us/uwp/api/windows.management.deployment.packagemanager.removepackageasync",
        ],
        ..NOTHING_EMPTIED
    },
];
