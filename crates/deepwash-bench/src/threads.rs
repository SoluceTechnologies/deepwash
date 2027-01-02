use std::thread::available_parallelism;

pub fn count_available_threads() -> usize {
    available_parallelism().map_or(1, usize::from)
}
