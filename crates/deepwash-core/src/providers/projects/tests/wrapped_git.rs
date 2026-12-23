use std::env;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{Pid, test_kill_process};
use tempfile::TempDir;

use super::child_process::run_in_child;
use super::fixtures::Workshop;
use crate::model::{CancelToken, Provider, ProviderError, ScanEvent};
use crate::parallel::share_between_threads;

const LONG_ENOUGH: Duration = Duration::from_secs(20);
const MUCH_LESS_THAN_THE_SLOW_GIT: Duration = Duration::from_secs(10);

fn run_with_git(test_name: &str, script: &str, test: impl FnOnce(&Path)) {
    let tools = TempDir::new().unwrap();
    let search_path = env::var_os("PATH").unwrap();
    let real_git = env::split_paths(&search_path)
        .map(|folder| folder.join("git"))
        .find(|program| program.is_file())
        .unwrap();
    let wrapper = tools.path().join("git");
    let text = format!(
        "#!/bin/sh\nhere='{}'\ngit='{}'\n{script}\nexec \"$git\" \"$@\"\n",
        tools.path().display(),
        real_git.display()
    );
    fs::write(&wrapper, text).unwrap();
    fs::set_permissions(&wrapper, Permissions::from_mode(0o755)).unwrap();
    let folders = [tools.path().to_path_buf()].into_iter();
    let folders = env::join_paths(folders.chain(env::split_paths(&search_path))).unwrap();
    let name = format!("providers::projects::tests::wrapped_git::{test_name}");
    run_in_child(&name, &[("PATH", &folders)], || {
        let search_path = env::var_os("PATH").unwrap();
        test(&env::split_paths(&search_path).next().unwrap());
    });
}

fn write_ignored_project(workshop: &Workshop, project: &str) {
    workshop.write(&format!("{project}/Cargo.toml"));
    workshop.write(&format!("{project}/target/output"));
    workshop.start_repository(project, "target\n");
}

#[test]
fn a_repository_with_200_candidates_is_asked_once_for_each_question() {
    let script = r#"echo "$*" >> "$here/log""#;
    let name = "a_repository_with_200_candidates_is_asked_once_for_each_question";
    run_with_git(name, script, |tools| {
        let workshop = Workshop::new();
        for index in 0..100 {
            workshop.write(&format!("mono/package-{index}/package.json"));
            workshop.write(&format!("mono/package-{index}/dist/bundle.js"));
            workshop.write(&format!("mono/package-{index}/.next/page.html"));
        }
        workshop.start_repository("mono", "dist\n.next\n");
        fs::remove_file(tools.join("log")).unwrap();
        assert_eq!(workshop.scan().items.len(), 200);
        let log = fs::read_to_string(tools.join("log")).unwrap();
        for question in ["ls-files", "check-ignore", "rev-parse"] {
            let calls = log.lines().filter(|line| line.contains(question));
            assert_eq!(calls.count(), 1, "{question}: {log}");
        }
        assert_eq!(log.lines().count(), 3, "{log}");
    });
}

const CHECK_IGNORE_BEFORE_GIT_2_26: &str = r#"
case " $* " in
*" -v "*) ;;
*" check-ignore "*)
    "$git" "$@" -v | tr '\0\n' '\n\0' | awk 'NR % 4 == 0' | tr '\0\n' '\n\0'
    exit 0 ;;
esac"#;

#[test]
fn an_exception_to_the_ignored_files_is_seen_with_a_git_older_than_2_26() {
    let name = "an_exception_to_the_ignored_files_is_seen_with_a_git_older_than_2_26";
    run_with_git(name, CHECK_IGNORE_BEFORE_GIT_2_26, |_| {
        let workshop = Workshop::new();
        write_ignored_project(&workshop, "ignored");
        workshop.write("kept/App.csproj");
        workshop.write("kept/bin/output");
        workshop.write("kept/bin/deploy.sh");
        workshop.start_repository("kept", "bin/*\n!bin/deploy.sh\n");
        let found = workshop.scan();
        assert!(found.is_ticked(&workshop, "ignored/target"));
        assert!(!found.is_ticked(&workshop, "kept/bin"));
    });
}

fn assert_nothing_is_ticked_without_an_answer(test_name: &str, question: &str) {
    let script = format!(r#"case "$*" in *{question}*) echo broken >&2; exit 1 ;; esac"#);
    run_with_git(test_name, &script, |_| {
        let workshop = Workshop::new();
        write_ignored_project(&workshop, "app");
        let found = workshop.scan();
        assert!(found.is_offered(&workshop, "app/target"));
        assert!(!found.is_ticked(&workshop, "app/target"));
        let refusal = workshop.ask_guard(found.get(&workshop, "app/target"));
        assert!(refusal.unwrap_err().contains("broken"));
    });
}

#[test]
fn an_unanswered_question_about_ignored_files_ticks_nothing() {
    let name = "an_unanswered_question_about_ignored_files_ticks_nothing";
    assert_nothing_is_ticked_without_an_answer(name, "check-ignore");
}

#[test]
fn an_unanswered_question_about_tracked_files_ticks_nothing() {
    let name = "an_unanswered_question_about_tracked_files_ticks_nothing";
    assert_nothing_is_ticked_without_an_answer(name, "ls-files");
}

#[test]
fn the_git_of_deepwash_does_not_make_a_project_in_use() {
    let name = "the_git_of_deepwash_does_not_make_a_project_in_use";
    run_with_git(name, "sleep 0.03", |_| {
        let workshop = Workshop::new();
        for index in 0..40 {
            write_ignored_project(&workshop, &format!("mono-{index}"));
        }
        let found = workshop.scan();
        let unticked = found.items.iter().filter(|item| !item.preselected);
        assert_eq!(unticked.count(), 0, "of {}", found.items.len());
        let refused = std::sync::Mutex::new(Vec::new());
        let one_project_at_once = found.items[..2].iter().cycle().take(80);
        share_between_threads(
            &one_project_at_once.collect::<Vec<_>>(),
            8,
            "test",
            &|_, item| {
                if let Err(reason) = workshop.ask_guard(item) {
                    refused.lock().unwrap().push(reason);
                }
            },
        );
        let refused = refused.into_inner().unwrap();
        assert!(refused.is_empty(), "{} of 80: {refused:?}", refused.len());
    });
}

type EndedScan = (Result<(), ProviderError>, Instant);

fn scan_in_background(
    workshop: &Workshop,
    cancel: &CancelToken,
) -> (mpsc::Receiver<ScanEvent>, thread::JoinHandle<EndedScan>) {
    let projects = workshop.projects(&[workshop.path("")], &[]);
    let (sender, receiver) = mpsc::channel();
    let cancel = cancel.clone();
    let scan = thread::spawn(move || (projects.scan(&cancel, &sender), Instant::now()));
    (receiver, scan)
}

const SLOW_IN_ONE_REPOSITORY: &str = r#"
case "$PWD" in
*/slow) if [ -e "$here/ready" ]; then echo $$ > "$here/pid"; sleep 60; fi ;;
esac"#;

fn write_a_slow_and_a_quick_project(tools: &Path) -> (Workshop, PathBuf) {
    let workshop = Workshop::new();
    write_ignored_project(&workshop, "slow");
    write_ignored_project(&workshop, "quick");
    fs::write(tools.join("ready"), "").unwrap();
    (workshop, tools.join("pid"))
}

#[test]
fn a_slow_repository_does_not_delay_the_sizes_of_the_others() {
    let name = "a_slow_repository_does_not_delay_the_sizes_of_the_others";
    run_with_git(name, SLOW_IN_ONE_REPOSITORY, |tools| {
        let (workshop, _) = write_a_slow_and_a_quick_project(tools);
        let cancel = CancelToken::new();
        let started = Instant::now();
        let (events, scan) = scan_in_background(&workshop, &cancel);
        let is_quick_size = |event: &ScanEvent| matches!(event, ScanEvent::Sized { id, preselected: true, .. } if id.contains("quick"));
        assert!(events.iter().any(|event| is_quick_size(&event)));
        let elapsed = started.elapsed();
        cancel.cancel();
        scan.join().unwrap().0.unwrap_err();
        assert!(elapsed < MUCH_LESS_THAN_THE_SLOW_GIT, "{elapsed:?}");
    });
}

#[test]
fn cancelling_does_not_wait_for_git_and_leaves_none_behind() {
    let name = "cancelling_does_not_wait_for_git_and_leaves_none_behind";
    run_with_git(name, SLOW_IN_ONE_REPOSITORY, |tools| {
        let (workshop, pid_file) = write_a_slow_and_a_quick_project(tools);
        let cancel = CancelToken::new();
        let (_events, scan) = scan_in_background(&workshop, &cancel);
        let gives_up = Instant::now() + LONG_ENOUGH;
        let read_id = || fs::read_to_string(&pid_file).ok()?.trim().parse().ok();
        let id: i32 = loop {
            if let Some(id) = read_id() {
                break id;
            }
            assert!(Instant::now() < gives_up);
            thread::sleep(Duration::from_millis(5));
        };
        let cancelled = Instant::now();
        cancel.cancel();
        let (outcome, returned) = scan.join().unwrap();
        assert_eq!(outcome, Err(ProviderError::Cancelled));
        let elapsed = returned - cancelled;
        println!("returned {elapsed:?} after cancelling");
        assert!(elapsed < MUCH_LESS_THAN_THE_SLOW_GIT, "{elapsed:?}");
        let is_running = test_kill_process(Pid::from_raw(id).unwrap()).is_ok();
        assert!(!is_running, "git is still running");
    });
}
