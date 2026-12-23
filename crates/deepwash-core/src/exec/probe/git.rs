use std::env;
use std::ffi::OsStr;
use std::process::Command;

const NOWHERE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };
const VARIABLE_PREFIX: &[u8] = b"GIT_";
const NO_PROTOCOL: &str = "none";

pub(super) fn isolate_git(command: &mut Command, arguments: &[&OsStr]) {
    for (name, _) in env::vars_os() {
        if is_git_variable(&name) {
            command.env_remove(name);
        }
    }
    command
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", NO_PROTOCOL)
        .env("LC_ALL", "C")
        .args(["--no-pager", "-c", "core.fsmonitor=false", "-c"])
        .arg(format!("core.hooksPath={NOWHERE}"));
    if arguments.first().is_some_and(|name| *name == "ls-files") {
        command.arg("--literal-pathspecs");
    }
}

pub(super) fn is_git_variable(name: &OsStr) -> bool {
    name.as_encoded_bytes()
        .to_ascii_uppercase()
        .starts_with(VARIABLE_PREFIX)
}
