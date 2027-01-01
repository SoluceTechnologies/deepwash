use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;
use std::path::PathBuf;

use crate::platform::Meta;

const MOST_LISTED: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigFile {
    pub path: PathBuf,
    pub size: u64,
    pub shown: Meta,
}

impl Ord for BigFile {
    fn cmp(&self, other: &Self) -> Ordering {
        let by_size = self.size.cmp(&other.size);
        by_size.then_with(|| other.path.cmp(&self.path))
    }
}

impl PartialOrd for BigFile {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Default)]
pub struct BiggestFiles {
    smallest_first: BinaryHeap<Reverse<BigFile>>,
}

impl BiggestFiles {
    pub fn offer(&mut self, size: u64, shown: &Meta, find_path: impl FnOnce() -> PathBuf) {
        if self.has_only_larger_than(size) {
            return;
        }
        self.keep(BigFile {
            path: find_path(),
            size,
            shown: shown.clone(),
        });
    }

    pub fn join(&mut self, other: Self) {
        for Reverse(file) in other.smallest_first {
            self.keep(file);
        }
    }

    pub fn list(self) -> Vec<BigFile> {
        let largest_first = self.smallest_first.into_sorted_vec().into_iter();
        largest_first.map(|Reverse(file)| file).collect()
    }

    fn has_only_larger_than(&self, size: u64) -> bool {
        let smallest = self.smallest_first.peek();
        self.smallest_first.len() == MOST_LISTED
            && smallest.is_some_and(|Reverse(smallest)| smallest.size > size)
    }

    fn keep(&mut self, file: BigFile) {
        self.smallest_first.push(Reverse(file));
        if self.smallest_first.len() > MOST_LISTED {
            self.smallest_first.pop();
        }
    }
}
