use std::env;
use std::path::{Path, PathBuf};

use crate::exec::trash::is_at_or_below;
use crate::platform::{Dirs, VariableLookup, read_account_home};
use crate::providers::find_trusted_data_folder;
use crate::safety::resolve_existing_part;

const USUAL_DATA_FOLDER: &str = ".local/share";
const TRASH: &str = "Trash";
const FOLDERS_OF_OTHER_PROGRAMS: [&str; 2] = ["snap", ".var/app"];

pub fn locate(dirs: &Dirs) -> Result<PathBuf, String> {
    let account_home = read_account_home().ok().flatten();
    let found = choose_trash(&dirs.home, account_home.as_deref(), &|name| {
        env::var_os(name)
    });
    found.ok_or_else(|| {
        "your home folder is inside the folder of a Snap or Flatpak program, which may be deleted with what it holds. Start Deepwash from an ordinary terminal".into()
    })
}

pub fn choose_trash(
    home: &Path,
    account_home: Option<&Path>,
    variables: VariableLookup,
) -> Option<PathBuf> {
    let home = resolve_existing_part(home);
    let moved = find_trusted_data_folder(&home, variables);
    let usual = resolve_existing_part(&home.join(USUAL_DATA_FOLDER));
    let homes: Vec<&Path> = [home.as_path()].into_iter().chain(account_home).collect();
    let may_vanish = |folder: &PathBuf| {
        homes.iter().any(|home| {
            let mut others = FOLDERS_OF_OTHER_PROGRAMS.iter();
            others.any(|other| is_at_or_below(folder, &resolve_existing_part(&home.join(other))))
        })
    };
    let mut folders = moved.into_iter().chain([usual]);
    let folder = folders.find(|folder| !may_vanish(folder))?;
    Some(folder.join(TRASH))
}
