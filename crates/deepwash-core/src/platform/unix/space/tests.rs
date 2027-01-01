use rustix::fs::statvfs;
use tempfile::tempdir;

use super::{free_space, total_space};

const ATTEMPTS: usize = 50;

#[test]
fn an_ordinary_disk_has_the_numbers_of_the_usual_question() {
    let folder = tempdir().unwrap();
    let usual = statvfs(folder.path()).unwrap();
    let total = usual.f_blocks * usual.f_frsize;
    assert_eq!(total_space(folder.path()).unwrap(), total);
    let is_same_free_space = (0..ATTEMPTS).any(|_| {
        let usual = statvfs(folder.path()).unwrap();
        free_space(folder.path()).unwrap() == usual.f_bavail * usual.f_frsize
    });
    assert!(is_same_free_space);
}
