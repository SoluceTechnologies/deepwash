use crate::platform::dirs::{
    Dirs, OWN_FOLDER_NAME, VariableLookup, read_required_folder, resolve_home,
};
use crate::platform::error::PlatformError;

pub fn locate_dirs(variables: VariableLookup) -> Result<Dirs, PlatformError> {
    let home = read_required_folder(variables, "USERPROFILE")?;
    let roaming_data = read_required_folder(variables, "APPDATA")?;
    let local_data = read_required_folder(variables, "LOCALAPPDATA")?.join(OWN_FOLDER_NAME);
    Ok(Dirs {
        home: resolve_home(home)?,
        config: roaming_data.join(OWN_FOLDER_NAME),
        state: local_data.join("log"),
        cache: local_data.join("cache"),
    })
}

#[cfg(test)]
mod tests;
