use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{list_places, resolve_once};
use crate::platform::normalize_for_comparison;

fn list_resolved_places(working_folder: &str, file: &str) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut asked = Vec::new();
    let mut resolve = |path: &Path| {
        asked.push(path.to_path_buf());
        Some(Path::new("real").join(asked.len().to_string()))
    };
    let given = [working_folder, file].map(Path::new);
    let places = given.map(|path| list_places(Some(path), &mut resolve));
    let places = places.concat();
    (places, asked)
}

#[test]
fn the_folder_and_the_file_of_a_program_are_kept_as_given_and_resolved() {
    let (places, _) = list_resolved_places("folder", "file");
    let real_folder = Path::new("real").join("1");
    let real_file = Path::new("real").join("2");
    let expected = [
        Path::new("folder"),
        &real_folder,
        Path::new("file"),
        &real_file,
    ];
    assert_eq!(places, expected.map(normalize_for_comparison));
}

#[test]
fn a_path_on_a_share_is_resolved_like_any_other() {
    let (_, asked) = list_resolved_places(r"\\server\share\project", r"\\server\share\tool.exe");
    assert_eq!(asked.len(), 2);
}

#[test]
fn a_path_given_twice_is_resolved_once() {
    let mut known_paths = HashMap::new();
    let mut asked = 0;
    for _ in 0..2 {
        let real_path = resolve_once(&mut known_paths, Path::new("given"), |_| {
            asked += 1;
            Some(PathBuf::from("real"))
        });
        assert_eq!(real_path, Some(PathBuf::from("real")));
    }
    assert_eq!(asked, 1);
}
