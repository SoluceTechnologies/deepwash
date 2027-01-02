use std::path::Path;

use crate::layout::{HARD_LINKED_NAME, INSTALL_RECORD_NAME};
use crate::random::scramble_with_splitmix64;

const START_OF_2023: u64 = 1_672_531_200;
const ONE_DAY: u64 = 86_400;
const TWO_YEARS: u64 = 2 * 365 * ONE_DAY;
const THIRTY_DAYS: u64 = 30 * ONE_DAY;

pub fn pick_modification_time(seed: u64, relative_path: &Path) -> u64 {
    let file_name = relative_path.file_name().unwrap_or_default();
    let path_shared_by_hard_links = if file_name == HARD_LINKED_NAME {
        Path::new(file_name)
    } else {
        relative_path
    };
    let hash = path_shared_by_hard_links
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(scramble_with_splitmix64(seed), |hash, &byte| {
            scramble_with_splitmix64(hash ^ u64::from(byte))
        });
    if file_name == INSTALL_RECORD_NAME {
        let newer_than_what_it_records = START_OF_2023 + TWO_YEARS;
        newer_than_what_it_records + hash % THIRTY_DAYS
    } else {
        START_OF_2023 + hash % TWO_YEARS
    }
}
