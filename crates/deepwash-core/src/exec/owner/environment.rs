use std::env;
use std::ffi::OsStr;
use std::process::Command;

use crate::safety::System;

const ENGLISH: &str = "C.UTF-8";
const KEPT_ON_UNIX: &[&str] = &["HOME", "LOGNAME", "TMPDIR", "USER"];
const KEPT_ON_WINDOWS: &[&str] = &[
    "APPDATA",
    "HOMEDRIVE",
    "HOMEPATH",
    "LOCALAPPDATA",
    "ProgramData",
    "SystemDrive",
    "SystemRoot",
    "TEMP",
    "TMP",
    "USERNAME",
    "USERPROFILE",
];

pub(super) fn clear_environment(command: &mut Command, search_path: &OsStr, also_kept: &[&str]) {
    let kept = match System::CURRENT {
        System::Windows => KEPT_ON_WINDOWS,
        System::Linux | System::MacOs => KEPT_ON_UNIX,
    };
    command.env_clear();
    for name in kept.iter().chain(also_kept) {
        if let Some(value) = env::var_os(name) {
            command.env(name, value);
        }
    }
    command.env("PATH", search_path).env("LC_ALL", ENGLISH);
}
