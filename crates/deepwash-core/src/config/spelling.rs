const KEYS: [&str; 8] = [
    "keep",
    "purge_paths",
    "recent_days",
    "stopped_days",
    "cache_days",
    "threads",
    "theme",
    "reduced_motion",
];
const MOST_WRONG_LETTERS: usize = 2;

pub(super) fn find_nearest_key(written: &str) -> Option<&'static str> {
    let written = written.to_lowercase().replace('-', "_");
    let measured = KEYS.map(|key| (count_wrong_letters(&written, key), key));
    let (wrong_letters, key) = measured.into_iter().min()?;
    (wrong_letters <= MOST_WRONG_LETTERS).then_some(key)
}

fn count_wrong_letters(written: &str, key: &str) -> usize {
    let key: Vec<char> = key.chars().collect();
    let mut costs: Vec<usize> = (0..=key.len()).collect();
    for (position, letter) in written.chars().enumerate() {
        let mut diagonal = costs[0];
        costs[0] = position + 1;
        for (index, expected) in key.iter().enumerate() {
            let replaced = diagonal + usize::from(letter != *expected);
            diagonal = costs[index + 1];
            costs[index + 1] = replaced.min(costs[index] + 1).min(diagonal + 1);
        }
    }
    costs[key.len()]
}
