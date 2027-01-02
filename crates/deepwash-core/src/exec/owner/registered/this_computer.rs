use std::env;
use std::path::{Path, PathBuf};

use super::offer::describe_uninstaller;
use super::written::{Surroundings, object_to_the_rights};
use crate::applications::{Application, RegistryView};
use crate::model::Target;
use crate::platform::{
    find_program_folders, find_windows_folder, read_elevation, read_product_name, resolve_path,
};

const TEMPORARY_BY_NAME: [&str; 2] = ["TEMP", "TMP"];
const TEMPORARY_OF_AN_ACCOUNT: [&str; 2] = ["LOCALAPPDATA", "Temp"];
const TEMPORARY_OF_WINDOWS: &str = "Temp";
const NO_LONGER_THERE: &str = "it is no longer there";
const NO_WINDOWS: &str = "the folder of Windows is not known";

pub(super) fn describe_uninstaller_here(application: &Application) -> Result<Target, String> {
    let windows = find_windows_folder().ok_or(NO_WINDOWS)?;
    let around = Surroundings {
        is_elevated: read_elevation().unwrap_or(true),
        temporary: list_temporary_folders(&windows),
        windows: write(&windows),
        find_real_file: &find_real_file,
        find_product_name: &|code| read_product_name(code).ok(),
    };
    describe_uninstaller(application, &around)
}

pub(super) fn object_to_the_rights_here(view: RegistryView, file: &str) -> Option<&'static str> {
    let folders = find_program_folders();
    let folders: Vec<String> = folders.iter().map(|folder| write(folder)).collect();
    let Some(real) = find_real_file(file) else {
        return Some(NO_LONGER_THERE);
    };
    object_to_the_rights(view, [file, &real], &folders)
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
