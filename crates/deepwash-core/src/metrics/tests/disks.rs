use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::metrics::disks::{DiskReader, describe_disks};
use crate::metrics::{DiskUse, Missing, Part, Rate};
use crate::platform::{DiskMount, Space};

fn mount(place: &str, disk: &str, is_remote: bool) -> DiskMount {
    DiskMount {
        place: place.into(),
        disk: disk.into(),
        is_remote,
    }
}

fn answer(_place: &Path) -> io::Result<Space> {
    Ok(Space {
        total: 1_000,
        free: 400,
    })
}

fn list_places(disks: &[(String, DiskUse)]) -> Vec<PathBuf> {
    disks.iter().map(|(_, disk)| disk.place.clone()).collect()
}

#[test]
fn a_remote_mount_is_named_and_never_asked() {
    let mounts = vec![
        mount("/", "main", false),
        mount("/work/server", "server:/export", true),
    ];
    let ask = |place: &Path| {
        assert_ne!(place, Path::new("/work/server"), "a server was asked");
        answer(place)
    };
    let mut missing = Vec::new();
    let disks = describe_disks(mounts, ask, &mut missing);
    assert_eq!(
        list_places(&disks),
        ["/", "/work/server"].map(PathBuf::from)
    );
    let (_, local) = &disks[0];
    assert_eq!((local.total, local.free), (Some(1_000), Some(400)));
    let (_, remote) = &disks[1];
    assert!(remote.is_remote);
    assert_eq!((remote.total, remote.free), (None, None));
    assert_eq!(missing.len(), 1);
    assert!(missing[0].why.contains("/work/server"));
    assert!(!missing[0].is_failure);
}

#[test]
fn one_disk_mounted_twice_is_shown_once() {
    let mounts = vec![
        mount("/srv/shared/part", "main", false),
        mount("/data", "second", false),
        mount("/", "main", false),
    ];
    let disks = describe_disks(mounts, answer, &mut Vec::new());
    assert_eq!(list_places(&disks), ["/", "/data"].map(PathBuf::from));
}

#[test]
fn a_disk_that_does_not_answer_loses_its_own_numbers_only() {
    let mounts = vec![
        mount("/", "main", false),
        mount("/broken\u{7}", "second", false),
        mount("/empty", "third", false),
    ];
    let ask = |place: &Path| match place.to_str() {
        Some("/") => answer(place),
        Some("/empty") => Ok(Space { total: 0, free: 0 }),
        _ => Err(io::ErrorKind::PermissionDenied.into()),
    };
    let mut missing = Vec::new();
    let disks = describe_disks(mounts, ask, &mut missing);
    let totals: Vec<_> = disks.iter().map(|(_, disk)| disk.total).collect();
    assert_eq!(totals, [Some(1_000), None, None]);
    assert!(missing.iter().all(|missing| missing.what == Part::Disks));
    assert_eq!(missing.len(), 2);
    assert!(missing.iter().all(|missing| missing.is_failure));
    assert!(!missing.iter().any(|missing| missing.why.contains('\u{7}')));
}

#[test]
fn the_activity_of_a_disk_goes_to_this_disk() {
    let count = |main: u64, second: u64| {
        HashMap::from([
            ("main".to_string(), [main, 2 * main]),
            ("second".to_string(), [second, second]),
        ])
    };
    let mounts = vec![
        mount("/", "main", false),
        mount("/data", "second", false),
        mount("/other", "unknown", false),
    ];
    let mut reader = DiskReader::default();
    let mut missing = Vec::new();
    let first = describe_disks(mounts.clone(), answer, &mut missing);
    let first = reader.add_activity(first, count(1_000, 50), None, &mut Vec::new());
    assert!(first.iter().all(|disk| disk.read.is_none()));

    let second = describe_disks(mounts, answer, &mut missing);
    let gap = Some(Duration::from_secs(1));
    let second = reader.add_activity(second, count(1_300, 50), gap, &mut missing);
    let rate = |bytes_per_second| Some(Rate { bytes_per_second });
    assert_eq!((second[0].read, second[0].written), (rate(300), rate(600)));
    assert_eq!((second[1].read, second[1].written), (rate(0), rate(0)));
    assert_eq!((second[2].read, second[2].written), (None, None));
    let parts: Vec<_> = missing.iter().map(|Missing { what, .. }| *what).collect();
    assert_eq!(parts, [Part::DiskActivity]);
}
