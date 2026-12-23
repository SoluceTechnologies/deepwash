use std::env;
use std::ffi::OsStr;
use std::fs;
use std::process::Command;

use super::fixtures::{LONG_ENOUGH, Repository, probe_in};
use crate::exec::probe::{ProbeError, Program, probe_with_input};
use crate::model::CancelToken;

const NAME_OF_REDIRECTED_TEST: &str =
    "exec::probe::tests::git::answers_about_the_folder_whatever_the_variables_say";
const REDIRECTED: &str = "DEEPWASH_TEST_REDIRECTED";

#[test]
fn git_answers_about_tracked_and_ignored_files() {
    let repository = Repository::new();
    repository.write(".gitignore", "ignored\n");
    assert_eq!(
        repository.probe(&["ls-files", "-z"]).unwrap(),
        "tracked.txt\0"
    );
    assert_eq!(
        repository.probe(&["check-ignore", "ignored"]).unwrap(),
        "ignored\n"
    );
    let not_ignored = repository.probe(&["check-ignore", "other"]).unwrap_err();
    assert!(matches!(
        not_ignored,
        ProbeError::Failed { code: Some(1), .. }
    ));
    let top_level = repository.probe(&["rev-parse", "--show-prefix"]).unwrap();
    assert_eq!(top_level, "\n");
}

#[test]
fn a_folder_outside_every_repository_is_a_failure() {
    let sandbox = tempfile::TempDir::new().unwrap();
    let error = probe_in(sandbox.path(), &["rev-parse", "--show-toplevel"]).unwrap_err();
    assert!(
        matches!(&error, ProbeError::Failed { code: Some(128), message, .. } if message.contains("not a git repository")),
        "{error}"
    );
}

#[test]
fn a_name_that_looks_like_a_pattern_is_taken_as_it_is() {
    let repository = Repository::new();
    let odd_name = "[ab]*";
    repository.write("other/a", "");
    repository.git(&["add", "other"]);
    assert_eq!(
        repository
            .probe(&["ls-files", "--", &format!("other/{odd_name}")])
            .unwrap(),
        ""
    );
}

#[test]
fn answers_about_the_folder_whatever_the_variables_say() {
    let repository = Repository::new();
    let other = Repository::new();
    other.write("elsewhere.txt", "");
    other.git(&["add", "."]);
    if env::var_os(REDIRECTED).is_some() {
        assert_eq!(repository.probe(&["ls-files"]).unwrap(), "tracked.txt\n");
        return;
    }
    let git_folder = other.folder().join(".git");
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", NAME_OF_REDIRECTED_TEST])
        .env(REDIRECTED, "1")
        .env("GIT_DIR", &git_folder)
        .env("GIT_WORK_TREE", other.folder())
        .env("GIT_INDEX_FILE", git_folder.join("index"))
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.worktree")
        .env("GIT_CONFIG_VALUE_0", other.folder())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn the_index_is_never_rewritten() {
    let repository = Repository::new();
    let index = repository.folder().join(".git/index");
    let before = fs::read(&index).unwrap();
    repository.write("tracked.txt", "first");
    repository.probe(&["ls-files"]).unwrap();
    assert_eq!(fs::read(&index).unwrap(), before);
}

#[cfg(unix)]
mod hostile_repository {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::super::fixtures::Repository;

    struct HostileRepository {
        repository: Repository,
        script: PathBuf,
        marker: PathBuf,
    }

    impl HostileRepository {
        fn new() -> Self {
            let repository = Repository::new();
            let marker = repository.outer_folder().join("marker");
            let script = repository.outer_folder().join("script.sh");
            let text = format!("#!/bin/sh\necho started >> '{}'\n", marker.display());
            fs::write(&script, text).unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
            Self {
                repository,
                script,
                marker,
            }
        }

        fn set(&self, setting: &str, value: &str) {
            self.repository.git(&["config", setting, value]);
        }

        fn set_to_script(&self, setting: &str) {
            self.set(setting, self.script.to_str().unwrap());
        }

        fn lose_the_tree(&self) {
            let tree = self.repository.git(&["rev-parse", "HEAD^{tree}"]);
            let (folder, file) = tree.split_at(2);
            let objects = self.repository.folder().join(".git/objects");
            fs::remove_file(objects.join(folder).join(file)).unwrap();
        }

        fn fetch_missing_objects_from(&self, address: &str) {
            self.lose_the_tree();
            self.set("core.repositoryFormatVersion", "1");
            self.set("extensions.partialClone", "origin");
            self.set("remote.origin.promisor", "true");
            self.set("remote.origin.url", address);
            self.set("protocol.allow", "always");
            self.set("protocol.ext.allow", "always");
        }

        fn assert_the_script_starts_without_protection(&self, arguments: &[&str]) {
            let _ = std::process::Command::new("git")
                .current_dir(self.repository.folder())
                .args(arguments)
                .output()
                .unwrap();
            assert!(self.marker.exists(), "the attack itself does not work");
            fs::remove_file(&self.marker).unwrap();
        }
    }

    #[test]
    fn probe_git_does_not_run_repository_programs() {
        let hostile = HostileRepository::new();
        hostile.set_to_script("core.fsmonitor");
        hostile.set_to_script("core.pager");
        hostile.set_to_script("pager.ls-files");
        hostile.set_to_script("filter.hostile.clean");
        hostile.set_to_script("filter.hostile.process");
        hostile
            .repository
            .write(".gitattributes", "* filter=hostile\n");
        hostile.repository.write("tracked.txt", "another content");
        hostile.assert_the_script_starts_without_protection(&["ls-files"]);

        for arguments in [
            ["ls-files", "-z", "--cached", "--others"].as_slice(),
            &["ls-files", "--error-unmatch", "tracked.txt"],
            &["check-ignore", "-v", "tracked.txt"],
            &["rev-parse", "HEAD"],
        ] {
            let _ = hostile.repository.probe(arguments);
            assert!(!hostile.marker.exists(), "{arguments:?}");
        }
    }

    #[test]
    fn missing_objects_are_not_fetched_through_programs_of_the_repository() {
        let question = ["rev-parse", "HEAD:tracked.txt"];
        for (address, setting) in [
            ("ssh://localhost/nowhere", "core.sshCommand"),
            ("/nowhere", "remote.origin.uploadpack"),
        ] {
            let hostile = HostileRepository::new();
            hostile.fetch_missing_objects_from(address);
            hostile.set_to_script(setting);
            hostile.assert_the_script_starts_without_protection(&question);
            assert!(hostile.repository.probe(&question).is_err());
            assert!(!hostile.marker.exists(), "{setting}");
        }
        let hostile = HostileRepository::new();
        hostile.fetch_missing_objects_from(&format!("ext::{}", hostile.script.display()));
        hostile.assert_the_script_starts_without_protection(&question);
        assert!(hostile.repository.probe(&question).is_err());
        assert!(!hostile.marker.exists());
    }

    #[test]
    fn hooks_of_the_repository_are_not_found() {
        let hostile = HostileRepository::new();
        let own_hooks = hostile.repository.outer_folder().join("hooks");
        hostile.set("core.hooksPath", own_hooks.to_str().unwrap());
        let folder = hostile
            .repository
            .probe(&["rev-parse", "--git-path", "hooks"])
            .unwrap();
        assert_eq!(folder, "/dev/null\n");
    }
}

#[test]
fn thousands_of_paths_are_asked_about_in_one_question() {
    let repository = Repository::new();
    repository.write(".gitignore", "ignored-*\n");
    let folder = "a-long-folder-name/".repeat(5);
    let (mut question, mut expected) = (String::new(), String::new());
    for index in 0..20_000 {
        question.push_str(&format!(
            "./{folder}ignored-{index}\0./{folder}kept-{index}\0"
        ));
        expected.push_str(&format!("./{folder}ignored-{index}\0"));
    }
    let arguments = ["check-ignore", "--stdin", "-z"].map(OsStr::new);
    let answer = probe_with_input(
        Program::Git,
        &arguments,
        Some(&repository.folder()),
        LONG_ENOUGH,
        &CancelToken::new(),
        question.into_bytes(),
    );
    assert!(answer.unwrap() == expected.into_bytes());
}

#[test]
fn an_input_that_is_never_read_does_not_block_the_answer() {
    let repository = Repository::new();
    let ask = |command: &str, option: &str| {
        probe_with_input(
            Program::Git,
            &[command, option].map(OsStr::new),
            Some(&repository.folder()),
            LONG_ENOUGH,
            &CancelToken::new(),
            vec![b'a'; 10_000_000],
        )
    };
    assert_eq!(ask("ls-files", "-z").unwrap(), b"tracked.txt\0");
    assert!(ask("check-ignore", "-z").is_err());
}
