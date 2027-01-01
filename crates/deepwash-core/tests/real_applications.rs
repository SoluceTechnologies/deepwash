use std::collections::BTreeMap;
use std::env;
use std::time::{Duration, Instant};

use deepwash_core::applications::{Application, TraceKind, list_installed};
use deepwash_core::model::CancelToken;
use deepwash_core::platform::Dirs;

const PERMISSION: &str = "DEEPWASH_TEST_REAL_APPLICATIONS";
const LONGEST_TIME: Duration = Duration::from_secs(3);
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

#[test]
fn what_is_installed_on_this_computer_is_listed() {
    if env::var_os(PERMISSION).is_none() {
        println!("NOT RUN: set {PERMISSION}=1 to list the applications of this computer");
        return;
    }
    let dirs = Dirs::from_env().unwrap();
    let started = Instant::now();
    let installed = list_installed(&dirs, &CancelToken::new());
    let time = started.elapsed();
    println!("listed in {time:?}");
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
    let problems = installed.unreadable.iter();
    let problems = problems.filter(|problem| !problem.why.contains(WORD_OF_A_CONTAINER));
    let problems: Vec<_> = problems.collect();
    assert!(problems.is_empty(), "{problems:#?}");
    assert!(installed.applications.len() + installed.others.len() > 0);
    assert!(time < LONGEST_TIME, "{time:?}");
}
