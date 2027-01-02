use std::collections::BTreeMap;
use std::env;
use std::time::{Duration, Instant};

use deepwash_core::applications::{
    Application, Installed, Source, TraceKind, list_installed_with_times,
};
use deepwash_core::model::CancelToken;
use deepwash_core::platform::Dirs;

const PERMISSION: &str = "DEEPWASH_TEST_REAL_APPLICATIONS";
const LONGEST_FIRST_TIME: Duration = Duration::from_secs(60);
const LONGEST_TIME: Duration = Duration::from_secs(15);
const WORD_OF_A_CONTAINER: &str = "in a container";

fn print_counts(title: &str, applications: &[Application]) {
    let mut counts = BTreeMap::new();
    for application in applications {
        let source = format!("{:?}", application.source);
        let count: &mut [usize; 2] = counts.entry(source).or_default();
        count[0] += 1;
        count[1] += usize::from(application.locked.is_some());
    }
    for (source, [all, locked]) in counts {
        println!("{title} {source}: {all}, {locked} of them locked");
    }
}

fn list_and_print_times(run: &str, dirs: &Dirs) -> (Duration, Installed) {
    let started = Instant::now();
    let (installed, times) = list_installed_with_times(dirs, &CancelToken::new());
    let whole = started.elapsed();
    println!("{run}: listed in {whole:?}");
    let mut by_name: BTreeMap<String, (usize, Duration)> = BTreeMap::new();
    for spent in times {
        let (count, time) = by_name.entry(spent.what).or_default();
        *count += 1;
        *time += spent.time;
    }
    for (what, (count, time)) in by_name {
        println!("{run}: {time:?} for {what}, {count} times");
    }
    (whole, installed)
}

fn is_every_package_locked(installed: &Installed) -> bool {
    let all = installed.applications.iter().chain(&installed.others);
    let packages = all.filter(|application| {
        matches!(
            application.source,
            Source::Apt | Source::Dnf | Source::Zypper | Source::Pacman
        )
    });
    let mut packages = packages.peekable();
    packages.peek().is_some() && packages.all(|package| package.locked.is_some())
}

#[test]
fn what_is_installed_on_this_computer_is_listed() {
    if env::var_os(PERMISSION).is_none() {
        println!("NOT RUN: set {PERMISSION}=1 to list the applications of this computer");
        return;
    }
    let dirs = Dirs::from_env().unwrap();
    let (first_time, _) = list_and_print_times("first run", &dirs);
    let (second_time, installed) = list_and_print_times("second run", &dirs);
    print_counts("applications", &installed.applications);
    print_counts("others", &installed.others);
    let dated = installed.applications.iter();
    let dated = dated.filter(|application| application.last_used.is_some());
    println!("with a date of last use: {}", dated.count());
    for kind in [
        TraceKind::FlatpakData,
        TraceKind::SnapData,
        TraceKind::BundleIdentifier,
        TraceKind::StoreData,
    ] {
        println!("{kind:?}: {}", installed.can_tell_what_is_gone(kind));
    }
    let is_in_a_container = installed
        .unreadable
        .iter()
        .any(|problem| problem.why.contains(WORD_OF_A_CONTAINER));
    assert!(is_in_a_container || !is_every_package_locked(&installed));
    let problems = installed.unreadable.iter();
    let problems = problems.filter(|problem| !problem.why.contains(WORD_OF_A_CONTAINER));
    let problems: Vec<_> = problems.collect();
    assert!(problems.is_empty(), "{problems:#?}");
    assert!(installed.applications.len() + installed.others.len() > 0);
    println!("first run: {first_time:?}, second run: {second_time:?}");
    assert!(first_time < LONGEST_FIRST_TIME, "{first_time:?}");
    assert!(second_time < LONGEST_TIME, "{second_time:?}");
}
