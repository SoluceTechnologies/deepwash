use std::path::Path;

use super::fixtures::{TemporaryHome, describe_folder, read_cleared_path};
use crate::safety::Refusal;

#[test]
fn short_names_cannot_hide_a_system_folder() {
    let short = Path::new(r"C:\PROGRA~1\Common Files");
    if !short.exists() {
        return;
    }
    let item = describe_folder(short, Path::new(r"C:\"));
    assert!(matches!(
        TemporaryHome::new().open_gate().check(&item),
        Err(Refusal::Protected { .. })
    ));
}

#[test]
fn a_verbatim_path_is_cleared_in_its_ordinary_form() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let verbatim = format!(r"\\?\{}", folder.display()).replace('/', r"\");
    let item = home.describe(Path::new(&verbatim));
    assert_eq!(read_cleared_path(&home.open_gate(), &item), folder);
}
