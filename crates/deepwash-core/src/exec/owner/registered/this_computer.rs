use std::env;
use std::path::{Path, PathBuf};

use super::offer::describe_uninstaller;
use super::written::Surroundings;
use crate::applications::Application;
use crate::model::Target;
use crate::platform::{find_program_folders, find_windows_folder, read_elevation, resolve_path};

const TEMPORARY_BY_NAME: [&str; 2] = ["TEMP", "TMP"];
const TEMPORARY_OF_AN_ACCOUNT: [&str; 2] = ["LOCALAPPDATA", "Temp"];
const TEMPORARY_OF_WINDOWS: &str = "Temp";
const NO_WINDOWS: &str = "the folder of Windows is not known";

pub(super) fn describe_uninstaller_here(application: &Application) -> Result<Target, String> {
    let windows = find_windows_folder().ok_or(NO_WINDOWS)?;
    let around = Surroundings {
        is_elevated: read_elevation().unwrap_or(true),
        temporary: list_temporary_folders(&windows),
        programs: find_program_folders()
            .iter()
            .map(|folder| write(folder))
            .collect(),
        windows: write(&windows),
        find_real_file: &find_real_file,
    };
    describe_uninstaller(application, &around)
}

fn list_temporary_folders(windows: &Path) -> Vec<String> {
    let [local_data, name] = TEMPORARY_OF_AN_ACCOUNT;
    let of_the_account = env::var_os(local_data).map(|folder| Path::new(&folder).join(name));
    let by_name = TEMPORARY_BY_NAME
        .iter()
        .filter_map(env::var_os)
        .map(PathBuf::from);
    let written: Vec<PathBuf> = by_name
        .chain(of_the_account)
        .chain([env::temp_dir(), windows.join(TEMPORARY_OF_WINDOWS)])
        .collect();
    let real = written
        .iter()
        .filter_map(|folder| resolve_path(folder).ok());
    let real: Vec<PathBuf> = real.collect();
    written
        .iter()
        .chain(&real)
        .map(|folder| write(folder))
        .collect()
}

fn find_real_file(file: &str) -> Option<String> {
    let real = resolve_path(Path::new(file)).ok()?;
    real.is_file().then(|| write(&real))
}

fn write(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
