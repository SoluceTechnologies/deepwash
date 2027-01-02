use std::io;
use std::path::{Path, PathBuf};

use super::{leads_to_a_volume, names_a_volume};

const NAME: &str = r"Volume{26a21bda-a627-11d7-9931-806e6f6e6963}\";

#[test]
fn a_target_that_names_a_volume_is_a_mounted_filesystem() {
    for prefix in [r"\\?\", r"\??\"] {
        for name in [NAME.to_string(), NAME.to_lowercase(), format!("{NAME}deep")] {
            assert!(names_a_volume(Path::new(&format!("{prefix}{name}"))));
        }
    }
}

#[test]
fn other_targets_are_ordinary_links() {
    for target in [
        r"C:\work\app",
        r"\\?\C:\Volume{1}\",
        r"\\server\Volume{1}",
        "Volume{1}",
        "../volume{1}",
        "",
    ] {
        assert!(!names_a_volume(Path::new(target)), "{target}");
    }
}

#[test]
fn a_link_whose_target_cannot_be_read_is_never_taken_for_an_ordinary_link() {
    const FILE_NOT_FOUND: i32 = 2;
    const ACCESS_DENIED: i32 = 5;
    const DEVICE_NOT_READY: i32 = 21;
    for code in [FILE_NOT_FOUND, ACCESS_DENIED, DEVICE_NOT_READY] {
        let unreadable = Err(io::Error::from_raw_os_error(code));
        assert!(leads_to_a_volume(unreadable).is_err(), "{code}");
    }
}

#[test]
fn a_link_type_that_the_standard_library_does_not_know_is_not_a_volume() {
    let unknown_type = Err(io::Error::other("Unsupported reparse point type"));
    assert!(!leads_to_a_volume(unknown_type).unwrap());
    assert!(!leads_to_a_volume(Ok(PathBuf::from("elsewhere"))).unwrap());
    assert!(leads_to_a_volume(Ok(PathBuf::from(format!(r"\\?\{NAME}")))).unwrap());
}
