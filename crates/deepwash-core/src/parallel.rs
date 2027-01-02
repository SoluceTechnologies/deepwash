use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

pub(crate) fn share_between_threads<T: Sync>(
    items: &[T],
    thread_count: usize,
    thread_name: &str,
    process: &(impl Fn(usize, &T) + Sync),
) {
    let next_position = AtomicUsize::new(0);
    let process_until_none_is_left = || {
        loop {
            let position = next_position.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(position) else {
                return;
            };
            process(position, item);
        }
    };
    thread::scope(|scope| {
        for _ in 1..thread_count.min(items.len()) {
            let _ = thread::Builder::new()
                .name(thread_name.into())
                .spawn_scoped(scope, process_until_none_is_left);
        }
        process_until_none_is_left();
    });
}
