use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::PathBuf;
use std::time::SystemTime;

const MOST_LISTED: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigFile {
    pub path: PathBuf,
    pub size: u64,
    pub modified: SystemTime,
}

type Rank = (u64, Reverse<PathBuf>, SystemTime);

#[derive(Default)]
pub struct BiggestFiles {
    smallest_first: BinaryHeap<Reverse<Rank>>,
}

impl BiggestFiles {
    pub fn offer(&mut self, size: u64, modified: SystemTime, find_path: impl FnOnce() -> PathBuf) {
        if self.has_only_larger_than(size) {
            return;
        }
        self.keep((size, Reverse(find_path()), modified));
    }

    pub fn join(&mut self, other: Self) {
        for Reverse(rank) in other.smallest_first {
            self.keep(rank);
        }
    }

    pub fn list(self) -> Vec<BigFile> {
        let largest_first = self.smallest_first.into_sorted_vec().into_iter();
        largest_first
            .map(|Reverse((size, Reverse(path), modified))| BigFile {
                path,
                size,
                modified,
            })
            .collect()
    }

    fn has_only_larger_than(&self, size: u64) -> bool {
        let smallest = self.smallest_first.peek();
        self.smallest_first.len() == MOST_LISTED
            && smallest.is_some_and(|Reverse((smallest, _, _))| *smallest > size)
    }

    fn keep(&mut self, rank: Rank) {
        self.smallest_first.push(Reverse(rank));
        if self.smallest_first.len() > MOST_LISTED {
            self.smallest_first.pop();
        }
    }
}
