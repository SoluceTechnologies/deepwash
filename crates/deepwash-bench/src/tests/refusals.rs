use std::fs;
use std::io::ErrorKind;

use tempfile::TempDir;

use crate::{MIN_FILES, TreeSpec, generate};

#[test]
fn too_few_files_is_an_error_that_states_the_minimum() {
    let folder = TempDir::new().unwrap();
    let spec = TreeSpec {
        files: MIN_FILES - 1,
        seed: 1,
        small_files: 0,
    };
    let error = generate(folder.path(), &spec).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidInput);
    assert!(error.to_string().contains(&MIN_FILES.to_string()));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn a_folder_that_is_not_empty_is_refused() {
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join("mine"), "keep").unwrap();
    let spec = TreeSpec {
        files: MIN_FILES,
        seed: 1,
        small_files: 0,
    };
    let error = generate(folder.path(), &spec).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::DirectoryNotEmpty);
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}
