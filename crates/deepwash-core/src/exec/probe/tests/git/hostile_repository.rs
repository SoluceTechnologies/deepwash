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
        &["ls-files", "-z", "--stage", "--debug"],
        &["ls-files", "-z", "--others", "--exclude-standard"],
        &["ls-tree", "-r", "-z", "HEAD"],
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
        let tree = ["ls-tree", "-r", "-z", "HEAD"];
        assert!(hostile.repository.probe(&tree).is_err());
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
