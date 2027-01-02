use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use super::fixtures::{explore, explore_with};
use crate::scan::tests::fixtures::{start_walker_with_threads, sum_allocated, write_file};

const A_DAY: Duration = Duration::from_secs(86_400);

fn write_file_of_age(path: &Path, bytes: usize, days: u32) {
    write_file(path, bytes);
    let modified = SystemTime::now() - A_DAY * days;
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(modified).unwrap();
}

#[test]
fn the_lists_keep_the_200_largest() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    for index in 0..210 {
        let folder = root.join(format!("{}", index % 7));
        write_file_of_age(&folder.join(format!("large-{index}")), 40_000, 500);
        write_file_of_age(&folder.join(format!("small-{index}")), 10, 500);
    }
    let larger = root.join("3/larger");
    write_file(&larger, 200_000);

    let explorations = [1, 16].map(|threads| {
        let (_, explored) = explore_with(&start_walker_with_threads(threads), root);
        explored
    });

    for explored in &explorations {
        let largest = &explored.largest;
        assert_eq!((largest.len(), explored.oldest.len()), (200, 200));
        assert_eq!(largest[0].path, larger);
        assert_eq!(largest[0].size, sum_allocated(&[&larger]));
        let size_and_path = |index: usize| (u64::MAX - largest[index].size, &largest[index].path);
        assert!((1..200).all(|index| size_and_path(index - 1) < size_and_path(index)));
        let is_large = |path: &Path| !path.to_string_lossy().contains("small");
        assert!(largest.iter().all(|file| is_large(&file.path)));
        assert!(explored.oldest.iter().all(|file| is_large(&file.path)));
    }
    assert_eq!(explorations[0], explorations[1]);
}

#[test]
fn a_file_changed_yesterday_is_not_old() {
    let sandbox = TempDir::new().unwrap();
    let (recent, old) = (sandbox.path().join("recent"), sandbox.path().join("old"));
    write_file_of_age(&recent, 50_000, 1);
    write_file_of_age(&sandbox.path().join("nearly-a-year"), 50_000, 364);
    write_file_of_age(&old, 20_000, 366);

    let (_, explored) = explore(sandbox.path());

    assert_eq!(explored.largest.len(), 3);
    let old_paths: Vec<_> = explored.oldest.iter().map(|file| &file.path).collect();
    assert_eq!(old_paths, [&old]);
    let modified = fs::metadata(&old).unwrap().modified().unwrap();
    assert_eq!(explored.oldest[0].shown.modified, modified);
}

#[test]
fn a_file_with_two_names_is_listed_once() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("first/file");
    write_file(&file, 2_000_000);
    fs::create_dir(sandbox.path().join("second")).unwrap();
    fs::hard_link(&file, sandbox.path().join("second/file")).unwrap();

    let (_, explored) = explore(sandbox.path());

    assert_eq!(explored.largest.len(), 1);
}
