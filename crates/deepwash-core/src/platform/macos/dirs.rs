use crate::platform::dirs::{
    Dirs, OWN_FOLDER_NAME, VariableLookup, read_required_folder, resolve_home,
};
use crate::platform::error::PlatformError;

pub fn locate_dirs(variables: VariableLookup) -> Result<Dirs, PlatformError> {
    let home = read_required_folder(variables, "HOME")?;
    Ok(Dirs {
        config: home.join(".config").join(OWN_FOLDER_NAME),
        state: home.join("Library/Logs").join(OWN_FOLDER_NAME),
        cache: home.join("Library/Caches").join(OWN_FOLDER_NAME),
        home: resolve_home(home)?,
    })
}

#[cfg(test)]
mod tests;
