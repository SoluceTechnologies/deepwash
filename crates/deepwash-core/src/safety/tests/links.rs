use std::fs;

use super::fixtures::{
    TemporaryHome, describe_folder, link_to_folder, read_cleared_path, with_method,
};
use crate::model::Method;
use crate::safety::Refusal;

#[test]
fn final_symlink_is_cleared_as_a_link() {
    let home = TemporaryHome::new();
    let target = home.create_folder(".ssh/keys");
    home.create_folder("projects/app");
    let link = home.path("projects/app/link");
    link_to_folder(&target, &link);
    let gate = home.open_gate();
    let item = home.describe(&link);
    assert_eq!(read_cleared_path(&gate, &item), link);

    let mut with_separator = link.clone().into_os_string();
    with_separator.push("/");
    let spelled_as_a_folder = home.describe(with_separator.as_ref());
    assert_eq!(read_cleared_path(&gate, &spelled_as_a_folder), link);
}

#[test]
fn the_contents_of_a_link_are_never_emptied() {
    let home = TemporaryHome::new();
    let target = home.create_folder("documents/photos");
    home.create_folder("projects/app");
    let link = home.path("projects/app/link");
    link_to_folder(&target, &link);
    let item = with_method(home.describe(&link), Method::EmptyContents);
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::NotAFolder { .. })
    ));
}

#[test]
fn linked_parent_into_protected_is_refused() {
    let home = TemporaryHome::new();
    let protected = home.create_folder(".gnupg");
    home.create_folder(".gnupg/target");
    home.create_folder("projects");
    let link = home.path("projects/app");
    link_to_folder(&protected, &link);
    let item = describe_folder(&link.join("target"), &link);
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::Protected { .. })
    ));
}

#[test]
fn a_linked_parent_is_replaced_by_its_real_location() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("work/app/target");
    home.create_folder("projects");
    let link = home.path("projects/app");
    link_to_folder(&home.path("work/app"), &link);
    let gate = home.open_gate();
    let item = describe_folder(&link.join("target"), &link);
    assert_eq!(read_cleared_path(&gate, &item), folder);

    let declared_elsewhere = describe_folder(&link.join("target"), &home.path("projects"));
    assert!(matches!(
        gate.check(&declared_elsewhere),
        Err(Refusal::OutsideRoot { .. })
    ));
}

#[test]
fn a_protected_folder_that_is_a_link_protects_its_target() {
    let home = TemporaryHome::new();
    let target = home.create_folder("dotfiles/browser/profile");
    let relative = if cfg!(windows) {
        "AppData/Roaming/Mozilla"
    } else if cfg!(target_os = "macos") {
        "Library/Application Support/Firefox"
    } else {
        ".config/chromium"
    };
    let link = home.path(relative);
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    link_to_folder(&home.path("dotfiles/browser"), &link);
    let gate = home.open_gate();
    for path in [target, home.path("dotfiles/browser"), link] {
        assert!(
            matches!(
                gate.check(&home.describe(&path)),
                Err(Refusal::Protected { .. })
            ),
            "{}",
            path.display()
        );
    }
}
