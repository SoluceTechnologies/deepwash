use std::path::Path;

use super::normalize_for_comparison;

#[test]
fn letter_case_is_ignored() {
    assert_eq!(
        normalize_for_comparison(Path::new("/Volumes/Backup")),
        normalize_for_comparison(Path::new("/volumes/BACKUP"))
    );
}

#[test]
fn both_names_of_the_data_volume_are_equal() {
    for (path, path_in_data_volume) in [
        ("/Users/me/mount", "/System/Volumes/Data/Users/me/mount"),
        ("/", "/System/Volumes/Data"),
    ] {
        assert_eq!(
            normalize_for_comparison(Path::new(path)),
            normalize_for_comparison(Path::new(path_in_data_volume))
        );
    }
}

#[test]
fn other_system_volumes_stay_distinct() {
    assert_ne!(
        normalize_for_comparison(Path::new("/System/Volumes/Database")),
        normalize_for_comparison(Path::new("/base"))
    );
}
