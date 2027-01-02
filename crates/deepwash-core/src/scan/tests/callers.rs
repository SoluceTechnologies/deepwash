use std::path::{Path, PathBuf};
use std::sync::{Barrier, Mutex};
use std::thread;

use rayon::ThreadPoolBuilder;
use tempfile::TempDir;

use super::fixtures::{
    enter, list_folder_names, measure, start_walker, start_walker_with_threads, without_context,
    write_file,
};
use crate::model::CancelToken;

const CALLER_THREADS: usize = 8;

fn write_folders_of_different_sizes(parent: &Path) -> Vec<PathBuf> {
    (0..CALLER_THREADS)
        .map(|index| {
            let folder = parent.join(format!("folder-{index}"));
            write_file(&folder.join("nested/file"), (index + 1) * 100_000);
            folder
        })
        .collect()
}

#[test]
fn walker_works_from_every_thread_of_a_larger_pool() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("nested/file");
    write_file(&file, 100_000);
    let walker = start_walker_with_threads(2);
    let larger_pool = ThreadPoolBuilder::new()
        .num_threads(CALLER_THREADS)
        .build()
        .unwrap();

    for path in [sandbox.path(), &file] {
        let expected = measure(path);
        let results = larger_pool.broadcast(|_| walker.measure(path, &CancelToken::new()));
        assert_eq!(results, vec![expected; CALLER_THREADS]);
    }
}

#[test]
fn walker_works_from_the_discovery_callback_of_another_walker() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path().to_path_buf();
    let folders = write_folders_of_different_sizes(&root);
    let measuring_walker = start_walker_with_threads(2);
    let every_thread_is_in_the_callback = Barrier::new(CALLER_THREADS);
    let results = Mutex::new(Vec::new());

    start_walker_with_threads(CALLER_THREADS).discover(
        without_context(std::slice::from_ref(&root)),
        &CancelToken::new(),
        &|folder, listing, ()| {
            if folder == root {
                return enter(list_folder_names(listing));
            }
            every_thread_is_in_the_callback.wait();
            let measured = measuring_walker.measure(folder, &CancelToken::new());
            results
                .lock()
                .unwrap()
                .push((folder.to_path_buf(), measured));
            enter(Vec::new())
        },
    );

    let mut results = results.into_inner().unwrap();
    results.sort_by(|(left, _), (right, _)| left.cmp(right));
    let expected: Vec<_> = folders
        .into_iter()
        .map(|folder| (folder.clone(), measure(&folder)))
        .collect();
    assert_eq!(results, expected);
}

#[test]
fn plain_threads_measuring_at_once_each_get_their_own_result() {
    let sandbox = TempDir::new().unwrap();
    let folders = write_folders_of_different_sizes(sandbox.path());
    let walker = start_walker();
    let every_thread_is_ready = Barrier::new(CALLER_THREADS);

    thread::scope(|scope| {
        for folder in &folders {
            scope.spawn(|| {
                let expected = measure(folder);
                every_thread_is_ready.wait();
                let measured = walker.measure(folder, &CancelToken::new());
                assert_eq!(measured, expected);
            });
        }
    });
}
