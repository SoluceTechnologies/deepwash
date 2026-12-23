use std::path::Path;

const PREFIXES: [&str; 2] = [r"\\?\volume{", r"\??\volume{"];

pub fn names_a_volume(link_target: &Path) -> bool {
    let target = link_target.to_string_lossy().to_lowercase();
    PREFIXES.iter().any(|prefix| target.starts_with(prefix))
}

#[cfg(test)]
mod tests;
