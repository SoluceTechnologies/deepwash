use std::path::Path;

use super::names_a_volume;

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
