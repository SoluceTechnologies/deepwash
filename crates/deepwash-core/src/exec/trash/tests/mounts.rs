use super::fixtures::Scene;
use crate::exec::namespace::{may_mount, mount, unmount};
use crate::exec::trash::TrashError;

#[test]
fn a_folder_shown_by_a_mount_is_another_filesystem_even_with_the_same_device() {
    if !may_mount(
        module_path!(),
        "a_folder_shown_by_a_mount_is_another_filesystem_even_with_the_same_device",
    ) {
        return;
    }
    let scene = Scene::new();
    let downloads = scene.home.path("Downloads");
    mount(&downloads, &downloads);
    let error = scene.take(&scene.file).unwrap_err();
    unmount(&downloads);
    assert!(
        matches!(error, TrashError::OtherFilesystem { .. }),
        "{error}"
    );
    assert_eq!(scene.list(""), ["files", "info"]);
    scene.assert_nothing_went();
}

#[test]
fn a_trash_that_is_a_mount_refuses_the_file_and_keeps_no_note() {
    if !may_mount(
        module_path!(),
        "a_trash_that_is_a_mount_refuses_the_file_and_keeps_no_note",
    ) {
        return;
    }
    let scene = Scene::new();
    scene.make_trash();
    mount(&scene.place, &scene.place);
    let error = scene.take(&scene.file).unwrap_err();
    unmount(&scene.place);
    assert!(
        matches!(error, TrashError::OtherFilesystem { .. }),
        "{error}"
    );
    scene.assert_nothing_went();
}
