use std::fs;
use std::path::{Path, PathBuf};

use toml_edit::DocumentMut;

use crate::platform::open_ordinary_file;

pub(super) const PACKAGE: &str = "deepwash";
const MARKS_OF_A_BUILD: [&str; 2] = [".cargo-lock", ".fingerprint"];
const END_OF_A_DEPENDENCY_LIST: &str = "d";
const RECORD_OF_HOMEBREW: &str = "INSTALL_RECEIPT.json";
const FOLDER_OF_HOMEBREW: &str = "Cellar";
const RECORD_OF_CARGO: &str = ".crates.toml";
const VERSION_OF_THE_RECORD: &str = "v1";
const FOLDER_OF_PROGRAMS: &str = "bin";
const MOST_BYTES: u64 = 10_000_000;

pub(super) fn is_in_a_build_folder(program: &Path) -> bool {
    let is_there = |file: PathBuf| fs::symlink_metadata(file).is_ok();
    let mut folders = program.ancestors().skip(1);
    is_there(program.with_extension(END_OF_A_DEPENDENCY_LIST))
        || folders.any(|folder| {
            MARKS_OF_A_BUILD
                .iter()
                .any(|mark| is_there(folder.join(mark)))
        })
}

pub(super) fn is_recorded_by_homebrew(program: &Path) -> bool {
    let Some(version) = find_folder_above_the_programs(program) else {
        return false;
    };
    let mut above = version.ancestors().skip(1);
    let is_named = |folder: Option<&Path>, name: &str| {
        folder.is_some_and(|folder| folder.file_name().is_some_and(|found| found == name))
    };
    is_named(above.next(), PACKAGE)
        && is_named(above.next(), FOLDER_OF_HOMEBREW)
        && version.join(RECORD_OF_HOMEBREW).is_file()
}

pub(super) fn find_root_of_cargo(program: &Path) -> Result<Option<PathBuf>, String> {
    let Some(root) = find_folder_above_the_programs(program) else {
        return Ok(None);
    };
    let record = root.join(RECORD_OF_CARGO);
    if fs::symlink_metadata(&record).is_err() {
        return Ok(None);
    }
    let explain = |why: String| format!("'{}' cannot be read: {why}", record.display());
    let text = read(&record).map_err(|error| explain(error.to_string()))?;
    let record: DocumentMut = text
        .parse()
        .map_err(|_| explain("it is not valid TOML".into()))?;
    let packages = record
        .get(VERSION_OF_THE_RECORD)
        .and_then(|packages| packages.as_table_like());
    let names_this_program = packages
        .into_iter()
        .flat_map(|packages| packages.iter())
        .any(|(package, programs)| {
            let programs = programs.as_array().into_iter().flatten();
            let mut programs = programs.filter_map(|name| name.as_str());
            package.split(' ').next() == Some(PACKAGE)
                && programs.any(|name| program.file_name().is_some_and(|file| file == name))
        });
    Ok(names_this_program.then(|| root.to_path_buf()))
}

fn find_folder_above_the_programs(program: &Path) -> Option<&Path> {
    let folder = program.parent()?;
    let is_usual = folder.file_name()? == FOLDER_OF_PROGRAMS;
    folder.parent().filter(|_| is_usual)
}

fn read(file: &Path) -> std::io::Result<String> {
    use std::io::Read;

    let mut text = String::new();
    open_ordinary_file(file)?
        .take(MOST_BYTES)
        .read_to_string(&mut text)?;
    Ok(text)
}
