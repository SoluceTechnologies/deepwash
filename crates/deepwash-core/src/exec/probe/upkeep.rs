use std::time::Duration;

use super::Program;
use super::installed::{CodeWhenUnowned, Files, Question};

const LONGEST_WAIT_OF_A_CHECK: Duration = Duration::from_secs(10);

const fn about_this_computer(program: Program, arguments: &'static [&'static str]) -> Question {
    Question {
        longest_wait: LONGEST_WAIT_OF_A_CHECK,
        ..Question::about_everything(program, arguments)
    }
}

pub(crate) const FAILED_SERVICES: Question = about_this_computer(
    Program::Systemctl,
    &[
        "list-units",
        "--state=failed",
        "--type=automount,mount,path,service,socket,swap,timer",
        "--plain",
        "--no-legend",
        "--no-pager",
        "--no-ask-password",
    ],
);

pub(crate) const FAILED_SERVICES_OF_THE_USER: Question = about_this_computer(
    Program::Systemctl,
    &[
        "--user",
        "list-units",
        "--state=failed",
        "--type=automount,mount,path,service,socket,swap,timer",
        "--plain",
        "--no-legend",
        "--no-pager",
        "--no-ask-password",
    ],
);

pub(crate) const TRIM_TIMER: Question = about_this_computer(
    Program::Systemctl,
    &[
        "show",
        "fstrim.timer",
        "--property=ActiveState",
        "--no-pager",
        "--no-ask-password",
    ],
);

pub(crate) const UNNEEDED_DEBIAN_PACKAGES: Question = about_this_computer(
    Program::AptGet,
    &[
        "--option=Dir::Log::Planner=/dev/null",
        "--option=Dir::Log::Solver=/dev/null",
        "--option=Debug::NoLocking=true",
        "--simulate",
        "autoremove",
    ],
);

pub(crate) const UNNEEDED_DEBIAN_PACKAGES_FOR_AN_ADMINISTRATOR: Question = about_this_computer(
    Program::AptGet,
    &[
        "--option=Dir::Cache::pkgcache=",
        "--option=Dir::Cache::srcpkgcache=",
        "--option=Dir::Log::Planner=/dev/null",
        "--option=Dir::Log::Solver=/dev/null",
        "--option=Debug::NoLocking=true",
        "--simulate",
        "autoremove",
    ],
);

pub(crate) const UNNEEDED_PACMAN_PACKAGES: Question =
    about_this_computer(Program::Pacman, &["--query", "--info"]);

pub(crate) const DAMAGED_PROPERTY_LISTS: Question = Question {
    files: Files::Many,
    unowned_files: CodeWhenUnowned::Exactly(1),
    ..about_this_computer(Program::Plutil, &["-lint"])
};

pub(crate) const LAST_OPTIMIZATIONS: Question = about_this_computer(
    Program::Wevtutil,
    &[
        "query-events",
        "Application",
        "/q:*[System[Provider[@Name='Microsoft-Windows-Defrag'] and (EventID=258)]]",
        "/c:20",
        "/rd:true",
        "/f:xml",
    ],
);
