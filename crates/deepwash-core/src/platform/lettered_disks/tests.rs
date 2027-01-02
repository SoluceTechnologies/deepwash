use std::path::{Path, PathBuf};

use super::{Volume, choose_lettered_disks};

fn volume(name: &str, places: Option<&[&str]>) -> Volume {
    Volume {
        name: name.into(),
        places: places.map(|places| places.iter().map(PathBuf::from).collect()),
    }
}

fn judge(place: &Path) -> Option<bool> {
    match place.to_str() {
        Some("D:") => None,
        Some("Z:") => Some(true),
        _ => Some(false),
    }
}

fn choose(volumes: Vec<Volume>, letters: &[&str]) -> (Vec<(String, String, bool)>, bool) {
    let letters = letters.iter().map(PathBuf::from).collect();
    let found = choose_lettered_disks(volumes, letters, judge);
    let disks = found.disks.into_iter();
    let disks = disks.map(|disk| {
        let place = disk.place.to_str().unwrap().to_string();
        (place, disk.disk, disk.is_remote)
    });
    (disks.collect(), found.is_whole)
}

fn expect(rows: &[(&str, &str, bool)]) -> Vec<(String, String, bool)> {
    let rows = rows.iter();
    rows.map(|(place, disk, is_remote)| (place.to_string(), disk.to_string(), *is_remote))
        .collect()
}

#[test]
fn a_letter_without_a_volume_is_listed_only_for_a_server() {
    let volumes = vec![
        volume("main", Some(&["C:", "C:/data"])),
        volume("disc", Some(&["D:"])),
        volume("recovery", Some(&[])),
    ];
    let (disks, is_whole) = choose(volumes, &["C:", "D:", "S:", "Z:"]);
    let expected = expect(&[
        ("C:", "main", false),
        ("C:/data", "main", false),
        ("Z:", "Z:", true),
    ]);
    assert_eq!(disks, expected);
    assert!(is_whole);
}

#[test]
fn a_volume_that_fails_does_not_hide_the_others() {
    let volumes = vec![volume("stick", None), volume("main", Some(&["C:"]))];
    let (disks, is_whole) = choose(volumes, &["C:", "D:", "E:"]);
    assert_eq!(disks, expect(&[("C:", "main", false), ("E:", "E:", false)]));
    assert!(!is_whole);
}
