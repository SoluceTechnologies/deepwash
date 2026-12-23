use std::path::PathBuf;

use crate::platform::dirs::{
    Dirs, OWN_FOLDER_NAME, VariableLookup, read_required_folder, resolve_home,
};
use crate::platform::error::PlatformError;

pub fn locate_dirs(variables: VariableLookup) -> Result<Dirs, PlatformError> {
    let home = read_required_folder(variables, "HOME")?;
    let locate_own_folder = |variable: &str, default: &str| {
        variables(variable)
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .unwrap_or_else(|| home.join(default))
            .join(OWN_FOLDER_NAME)
    };
    Ok(Dirs {
        config: locate_own_folder("XDG_CONFIG_HOME", ".config"),
        state: locate_own_folder("XDG_STATE_HOME", ".local/state"),
        cache: locate_own_folder("XDG_CACHE_HOME", ".cache"),
        home: resolve_home(home)?,
    })
}

#[cfg(test)]
mod tests;
