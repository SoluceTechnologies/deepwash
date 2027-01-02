use std::env;
use std::ffi::OsStr;
use std::process::Command;

const NO_SETTINGS: &str = if cfg!(windows) {
    "NUL"
} else {
    "/dev/no-docker-settings"
};
const VARIABLE_PREFIX: &str = "DOCKER_";
const PROXY_SUFFIX: &str = "_PROXY";
const ENGINE_OPTION: &str = "--host";
const CERTIFICATE_OPTIONS: [&str; 3] = ["--tlscacert", "--tlscert", "--tlskey"];
const CERTIFICATE_CHECK: &str = "--tlsverify";
const DISK_USAGE: [&str; 5] = ["system", "df", "--verbose", "--format", "{{json .}}"];

pub(super) fn isolate_docker(command: &mut Command) {
    for (name, _) in env::vars_os() {
        if changes_docker(&name) {
            command.env_remove(name);
        }
    }
    command
        .env("DOCKER_CONFIG", NO_SETTINGS)
        .env("DOCKER_CLI_HINTS", "false")
        .env("LC_ALL", "C");
}

pub(super) fn changes_docker(variable: &OsStr) -> bool {
    let name = variable.to_string_lossy().to_uppercase();
    name.starts_with(VARIABLE_PREFIX) || name.ends_with(PROXY_SUFFIX)
}

pub(super) fn find_risky_docker_argument<'a>(arguments: &[&'a OsStr]) -> Option<&'a OsStr> {
    let mut remaining = arguments;
    let mut names_the_engine = false;
    loop {
        match remaining {
            [option, _, others @ ..] if *option == ENGINE_OPTION => {
                names_the_engine = true;
                remaining = others;
            }
            [option, _, others @ ..] if CERTIFICATE_OPTIONS.iter().any(|known| option == known) => {
                remaining = others;
            }
            [option, others @ ..] if *option == CERTIFICATE_CHECK => remaining = others,
            _ => break,
        }
    }
    if !names_the_engine {
        return Some(OsStr::new("a question without --host"));
    }
    if remaining.len() < DISK_USAGE.len() {
        return Some(OsStr::new("an incomplete question"));
    }
    let mut accepted = DISK_USAGE.iter();
    remaining
        .iter()
        .find(|argument| accepted.next().is_none_or(|known| **argument != *known))
        .copied()
}
