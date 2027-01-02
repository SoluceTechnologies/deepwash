use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::fixtures::Removals;
use crate::model::State;
use crate::platform::{MadeUpProgram, RunningPrograms};
use crate::providers::uninstall::package_files::PackageFiles;

struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(removals: &Removals, place: &str) -> Started {
    let program = removals.system.in_root(place);
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    let mut copy = Command::new("/bin/cp");
    let copied = copy.arg("/bin/sh").arg(&program).status().unwrap();
    assert!(copied.success());
    let mut waiting = Command::new(&program);
    let waiting = waiting.args(["-c", "read line"]).stdin(Stdio::piped());
    let started = Started(waiting.spawn().unwrap());
    let proof = format!("/proc/{}/exe", started.0.id());
    let begun = Instant::now();
    while fs::read_link(&proof).ok().as_deref() != Some(program.as_path()) {
        assert!(begun.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(5));
    }
    started
}

#[test]
fn a_running_application_is_refused() {
    let mut removals = Removals::with_apt();
    removals.install("draw", "").install("engine", "library");
    removals.needs("engine", "draw");
    removals.append("files/engine", "opt/draw/made-up-engine\n");
    removals.workshop.plan = removals.scan();
    let running = start(&removals, "opt/draw/made-up-engine");
    let why = removals.explain("draw");
    assert!(why.contains("made-up-engine is running"), "{why}");
    let applied = removals.apply_plan(&["draw"]);
    let why = applied.explain_skip(&removals.identify("draw"));
    assert!(why.contains("is running"), "{why}");
    assert_eq!(removals.count_runs(), 0);
    drop(running);
    assert_eq!(removals.find("draw").state, State::Available);
}

#[test]
fn a_running_snap_is_refused() {
    let removals = super::snaps::prepare();
    let _running = start(&removals, "snap/draw/97/bin/made-up-drawing");
    let why = removals.explain("draw");
    assert!(why.contains("is running"), "{why}");
}

#[test]
fn without_the_list_of_programs_nothing_goes() {
    let removals = Removals::with_apt();
    removals.install("draw", "");
    let mut view = removals.view();
    view.programs_are_known = false;
    let item = view.scan().items.remove(0);
    let State::Skipped(why) = item.state else {
        panic!("{item:?}");
    };
    assert!(why.text.contains("could not be listed"), "{why:?}");
}

#[test]
fn the_terminal_in_which_deepwash_runs_is_refused() {
    let listed = ["/opt/term/made-up-terminal", "/usr/bin/made-up-shell"];
    let files = PackageFiles::of_packages(listed.map(PathBuf::from).to_vec());
    for (name, file, is_running) in [
        ("other", Some("/opt/term/made-up-terminal"), true),
        ("made-up-shell", Some("/usr/bin/python3"), true),
        ("other", Some("/opt/term/other"), false),
        ("other", None, false),
    ] {
        let waiting = MadeUpProgram {
            file: file.map(PathBuf::from),
            ..MadeUpProgram::named(name)
        };
        let programs = RunningPrograms::make_up(&[], &[waiting]);
        let found = files.find_running(&programs);
        assert_eq!(found.is_some(), is_running, "{name} {file:?}: {found:?}");
    }
}

#[test]
fn a_service_of_a_package_is_stopped_and_not_closed() {
    let removals = Removals::with_apt();
    removals.install("draw", "");
    removals.append("files/draw", "usr/sbin/draw-server-of-acme\n");
    removals.append("files/draw", "usr/lib/systemd/system/draw.service\n");
    let unit = removals
        .system
        .in_root("usr/lib/systemd/system/draw.service");
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    fs::write(unit, "ExecStart=/usr/sbin/draw-server-of-acme\n").unwrap();
    let _running = start(&removals, "usr/sbin/draw-server-of-acme");
    let why = removals.explain("draw");
    for part in [
        "draw-server-of-acme is running as a service",
        "systemctl stop draw.service",
    ] {
        assert!(why.contains(part), "{why}");
    }
    assert!(!why.contains("Close it"), "{why}");
}
