use std::io;
use std::path::{Path, PathBuf};

const PREFIXES: [&str; 2] = [r"\\?\volume{", r"\??\volume{"];

pub fn leads_to_a_volume(link_target: io::Result<PathBuf>) -> io::Result<bool> {
    match link_target {
        Ok(target) => Ok(names_a_volume(&target)),
        Err(error) if is_unknown_link_type(&error) => Ok(false),
        Err(error) => Err(error),
    }
}

fn is_unknown_link_type(error: &io::Error) -> bool {
    error.raw_os_error().is_none()
}

fn names_a_volume(link_target: &Path) -> bool {
    let target = link_target.to_string_lossy().to_lowercase();
    PREFIXES.iter().any(|prefix| target.starts_with(prefix))
}

#[cfg(test)]
mod tests;
