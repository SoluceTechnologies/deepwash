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
    let ask_usual_free_space = || {
        let usual = statvfs(folder.path()).unwrap();
        usual.f_bavail * usual.f_frsize
    };
    let is_same_free_space = (0..ATTEMPTS).any(|_| {
        let before = ask_usual_free_space();
        let free = free_space(folder.path()).unwrap();
        let after = ask_usual_free_space();
        (before.min(after)..=before.max(after)).contains(&free)
    });
    assert!(is_same_free_space);
}
