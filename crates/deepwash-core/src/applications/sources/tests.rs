use tempfile::TempDir;

use super::{gather, list_installed};
use crate::applications::times::Times;
use crate::applications::{Application, Installed, Source, TraceKind};
use crate::model::CancelToken;
use crate::test_dirs::make_dirs;

#[test]
fn a_search_that_stops_leaves_the_others_and_an_incomplete_list() {
    let whole = || {
        Installed {
            applications: vec![Application::new(Source::Snap, "draw".into())],
            ..Installed::default()
        }
        .tell_when_whole(TraceKind::SnapData)
    };
    let times = Times::default();
    let broken = || panic!("made-up defect");
    let installed = gather(&[("broken", &broken), ("whole", &whole)], &times);
    let times = times.take();
    let names: Vec<&str> = times.iter().map(|spent| spent.what.as_str()).collect();
    assert_eq!(names, ["whole"]);
    assert_eq!(installed.applications.len(), 1);
    assert_eq!(installed.unreadable.len(), 1);
    assert!(installed.can_tell_what_is_gone(TraceKind::SnapData));
    assert!(!installed.can_tell_what_is_gone(TraceKind::FlatpakData));
}

#[test]
fn a_cancelled_search_says_so_and_can_tell_nothing() {
    let sandbox = TempDir::new().unwrap();
    let dirs = make_dirs(sandbox.path());
    std::fs::create_dir(&dirs.home).unwrap();
    let cancel = CancelToken::new();
    cancel.cancel();
    let installed = list_installed(&dirs, &cancel);
    let mut problems = installed.unreadable.iter();
    assert!(problems.any(|problem| problem.why.contains("cancelled")));
    for kind in [
        TraceKind::FlatpakData,
        TraceKind::SnapData,
        TraceKind::BundleIdentifier,
        TraceKind::StoreData,
    ] {
        assert!(!installed.can_tell_what_is_gone(kind), "{kind:?}");
    }
}
