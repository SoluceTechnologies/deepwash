use std::io;
use std::path::Path;
use std::process::Command;

const SETTINGS_WITH_HOME_FOLDER_DEFAULTS: [&str; 3] =
    ["core.excludesFile", "core.attributesFile", "core.hooksPath"];

pub fn create_repository_with_index(folder: &Path) -> io::Result<()> {
    run_isolated_git(
        folder,
        &["init", "-q", "--template=", "--initial-branch=main"],
    )?;
    let add_without_searching_parent_repositories =
        ["--git-dir=.git", "--work-tree=.", "add", "--all"];
    run_isolated_git(folder, &add_without_searching_parent_repositories)
}

fn run_isolated_git(folder: &Path, arguments: &[&str]) -> io::Result<()> {
    let null_device = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let mut command = Command::new("git");
    command.current_dir(folder);
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"GIT_") {
            command.env_remove(name);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", null_device)
        .env("GIT_ATTR_NOSYSTEM", "1");
    for setting in SETTINGS_WITH_HOME_FOLDER_DEFAULTS {
        command.arg("-c").arg(format!("{setting}={null_device}"));
    }
    command.args(["-c", "core.autocrlf=false"]);
    let status = command.args(arguments).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "git {arguments:?} failed: {status}"
        )))
    }
}
