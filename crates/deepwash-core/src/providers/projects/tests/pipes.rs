use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::fixtures::{Found, Workshop, collect};
use super::records::{NPM, PNPM};
use super::workspaces::{PACKAGES, write_npm_workspace, write_pnpm_workspace};
use crate::test_pipe::replace_by_a_pipe;

const LONGEST_SCAN: Duration = Duration::from_secs(20);

fn scan_in_time(workshop: &Workshop) -> Found {
    let projects = workshop.projects(&[workshop.path("")], &[]);
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(collect(&projects)));
    let found = receiver.recv_timeout(LONGEST_SCAN);
    found.expect("the scan waits for a pipe")
}

#[test]
fn a_pipe_in_the_place_of_the_history_of_git_is_never_waited_for() {
    let workshop = Workshop::new();
    workshop.write("app/Cargo.toml");
    workshop.write("app/target/output");
    replace_by_a_pipe(&workshop.path("app/.git"));
    let found = scan_in_time(&workshop);
    assert!(found.is_offered(&workshop, "app/target"));
    assert!(!found.is_ticked(&workshop, "app/target"));
    let reasons = found.list_reasons(&workshop, "app/target");
    assert!(reasons[0].contains("Git could not say"), "{reasons:?}");
}

#[test]
fn a_pipe_in_the_place_of_an_install_record_is_never_waited_for() {
    for (write_workspace, record, replaced) in [
        (
            write_npm_workspace as fn(&Workshop, &str),
            NPM,
            ".package-lock.json",
        ),
        (write_pnpm_workspace, PNPM, ".modules.yaml"),
        (write_pnpm_workspace, PNPM, ".pnpm/lock.yaml"),
    ] {
        let workshop = Workshop::new();
        write_workspace(&workshop, record);
        assert!(workshop.scan().is_ticked(&workshop, PACKAGES));
        let record = Path::new("mono/node_modules").join(replaced);
        replace_by_a_pipe(&workshop.path(record.to_str().unwrap()));
        let found = scan_in_time(&workshop);
        assert!(!found.is_ticked(&workshop, PACKAGES), "{replaced}");
    }
}
