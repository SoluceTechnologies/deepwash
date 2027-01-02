const SHOWN_AT_MOST: usize = 3;
const LONGEST_COMPARED: usize = 100;

pub fn find_nearest<'name>(
    wanted: &str,
    names: impl Iterator<Item = &'name str>,
) -> Vec<&'name str> {
    let wanted = wanted.to_lowercase();
    let length = wanted.chars().count();
    if wanted.is_empty() || length > LONGEST_COMPARED {
        return Vec::new();
    }
    let ranked = names.filter_map(|name| {
        let is_part = name.contains(&wanted);
        let distance = count_changes(&wanted, name);
        let is_near = is_part || distance <= length.div_ceil(3);
        is_near.then_some((!is_part, distance, name))
    });
    let mut ranked: Vec<_> = ranked.collect();
    ranked.sort_unstable();
    let nearest = ranked.into_iter().take(SHOWN_AT_MOST);
    nearest.map(|(_, _, name)| name).collect()
}

fn count_changes(from: &str, to: &str) -> usize {
    let to: Vec<char> = to.chars().collect();
    let mut row: Vec<usize> = (0..=to.len()).collect();
    for (line, letter) in from.chars().enumerate() {
        let mut next = vec![line + 1];
        for (column, other) in to.iter().enumerate() {
            let changed = row[column] + usize::from(letter != *other);
            next.push(changed.min(row[column + 1] + 1).min(next[column] + 1));
        }
        row = next;
    }
    row.last().copied().unwrap_or_default()
}

#[cfg(test)]
mod tests;
