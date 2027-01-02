use std::collections::HashSet;
use std::ops::Add;
use std::path::Path;

use super::{Item, Size};

pub fn list_outermost<'plan>(items: &[&'plan Item]) -> Vec<&'plan Item> {
    let folders: HashSet<&Path> = items.iter().filter_map(|item| item.find_path()).collect();
    let mut seen = HashSet::new();
    let mut is_outermost = |item: &Item| {
        let Some(path) = item.find_path() else {
            return true;
        };
        let mut folders_above = path.ancestors().skip(1);
        !folders_above.any(|folder| folders.contains(folder)) && seen.insert(path.to_path_buf())
    };
    let outermost = items.iter().filter(|item| is_outermost(item));
    outermost.copied().collect()
}

pub fn add_sizes(items: &[&Item]) -> Size {
    let sizes = list_outermost(items).into_iter().map(|item| item.size);
    sizes.reduce(Size::add).unwrap_or(Size::Exact(0))
}
