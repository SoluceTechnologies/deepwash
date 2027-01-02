use std::env;
use std::path::{Path, PathBuf};

use crate::exec::trash::is_at_or_below;
use crate::platform::{Dirs, VariableLookup, read_account_home};
use crate::providers::{Trust, find_moved_data_folder};
use crate::safety::resolve_existing_part;
use crate::sanitize::clean_text;

const USUAL_DATA_FOLDER: &str = ".local/share";
const INSIDE_ANOTHER_PROGRAM: &str = "your home folder is inside the folder of a Snap or Flatpak program, which may be deleted with what it holds. Start Deepwash from an ordinary terminal";
const TRASH: &str = "Trash";
const FOLDERS_OF_OTHER_PROGRAMS: [&str; 2] = ["snap", ".var/app"];

pub fn locate(dirs: &Dirs) -> Result<PathBuf, String> {
    let account_home = read_account_home().ok().flatten();
    choose_trash(&dirs.home, account_home.as_deref(), &|name| {
        env::var_os(name)
    })
}

pub fn choose_trash(
    home: &Path,
    account_home: Option<&Path>,
    variables: VariableLookup,
) -> Result<PathBuf, String> {
    let home = resolve_existing_part(home);
    let usual = resolve_existing_part(&home.join(USUAL_DATA_FOLDER));
    let homes: Vec<&Path> = [home.as_path()].into_iter().chain(account_home).collect();
    let may_vanish = |folder: &Path| {
        homes.iter().any(|home| {
            let mut others = FOLDERS_OF_OTHER_PROGRAMS.iter();
            others.any(|other| is_at_or_below(folder, &resolve_existing_part(&home.join(other))))
        })
    };
    let moved = find_moved_data_folder(&home, variables);
    let folder = match moved.filter(|moved| !may_vanish(&moved.folder)) {
        Some(moved) if moved.trust == Trust::Strange => {
            return Err(say_strange(moved.variable, &moved.folder));
        }
        Some(moved) => moved.folder,
        None if may_vanish(&usual) => return Err(INSIDE_ANOTHER_PROGRAM.into()),
        None => usual,
    };
    Ok(folder.join(TRASH))
}

fn say_strange(variable: &str, folder: &Path) -> String {
    format!(
        "{variable} leads to '{}', which may belong to you or to another use, so Deepwash does not use the Trash there. Move it to the Trash in your file manager, or change the variable",
        clean_text(folder.as_os_str())
    )
}
