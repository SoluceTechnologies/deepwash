use std::path::PathBuf;

use super::show;
use crate::platform::{Dirs, normalize_for_comparison, read_account_home, resolve_path};

pub fn find_home_of_the_account(dirs: &Dirs) -> Result<PathBuf, String> {
    let home = read_account_home().ok().flatten();
    let home = home.and_then(|home| resolve_path(&home).ok());
    let home = home.ok_or("the home folder of your account cannot be found")?;
    let used = resolve_path(&dirs.home).unwrap_or_else(|_| dirs.home.clone());
    if normalize_for_comparison(&home) == normalize_for_comparison(&used) {
        return Ok(home);
    }
    Err(format!(
        "the system uses the Trash of '{}', and your home folder is set to '{}'",
        show(&home),
        show(&used)
    ))
}
