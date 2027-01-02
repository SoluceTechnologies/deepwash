use std::fs;

use super::fixtures::Repository;
use crate::exec::probe::ProbeError;

#[test]
fn a_command_that_may_write_is_never_started() {
    let repository = Repository::new();
    let untracked = repository.write("untracked.txt", "only copy");
    for arguments in [
        ["clean", "-fdx"].as_slice(),
        &["-c", "alias.x=!true", "ls-files"],
        &["--exec-path=.", "ls-files"],
        &["LS-FILES"],
        &[],
    ] {
        let refusal = repository.probe(arguments).unwrap_err();
        assert!(
            matches!(refusal, ProbeError::NotReadOnly { .. }),
            "{arguments:?}"
        );
    }
    assert_eq!(fs::read_to_string(untracked).unwrap(), "only copy");
}

#[test]
fn only_the_listed_options_are_accepted() {
    let repository = Repository::new();
    for arguments in [
        ["ls-files", "-m"].as_slice(),
        &["ls-files", "--modified"],
        &["ls-files", "--mod"],
        &["ls-files", "-zm"],
        &["ls-files", "-x", "--", "-m"],
        &["ls-files", "--exclude", "--", "-m"],
        &["ls-files", "--cach"],
        &["ls-files", "-"],
        &["ls-tree", "--format=x", "HEAD"],
        &["ls-tree", "-rz", "HEAD"],
        &["check-ignore", "--error-unmatch", "file"],
        &["rev-parse", "--parseopt"],
    ] {
        let refusal = repository.probe(arguments).unwrap_err();
        assert!(
            matches!(refusal, ProbeError::NotReadOnly { .. }),
            "{arguments:?}"
        );
    }
}

#[test]
fn a_file_named_like_a_refused_option_can_be_asked_about() {
    let repository = Repository::new();
    repository.write("-m", "");
    repository.git(&["add", "--", "-m"]);
    assert_eq!(
        repository.probe(&["ls-files", "-z", "--", "-m"]).unwrap(),
        "-m\0"
    );
}
