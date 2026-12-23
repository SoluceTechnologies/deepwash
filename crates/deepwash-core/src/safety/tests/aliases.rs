use std::path::{Path, PathBuf};

use super::fixtures::{TemporaryHome, link_to_folder};
use crate::platform::metadata;
use crate::safety::comparable_path::ComparablePath;
use crate::safety::disk_place::DiskPlace;
use crate::safety::forbidden_folder::{ForbiddenFolder, Overlap, Reach};
use crate::safety::system::System;

fn protect(path: PathBuf, reach: Reach) -> ForbiddenFolder {
    let mut folder = ForbiddenFolder::new(System::CURRENT, path, reach);
    folder.learn_from_disk();
    folder
}

fn compare(path: &Path) -> ComparablePath {
    ComparablePath::new(System::CURRENT, path)
}

fn find_under_another_name(folder: &ForbiddenFolder, path: &Path) -> Option<Overlap> {
    let place = DiskPlace::observe(path, &metadata(path).unwrap()).unwrap();
    folder.find_overlap_on_disk(&compare(Path::new("/another/name")), &place)
}

#[test]
fn another_name_of_a_protected_folder_is_recognised_on_disk() {
    let home = TemporaryHome::new();
    let secret = home.create_folder("vault/secret");
    let below = home.create_folder("vault/secret/deep/target");
    let beside = home.create_folder("vault/other");
    let folder = protect(secret.clone(), Reach::Subtree);
    let find = |path: &Path| find_under_another_name(&folder, path);
    assert_eq!(find(&secret), Some(Overlap::Same));
    assert_eq!(find(&below), Some(Overlap::Inside));
    assert_eq!(find(&home.path("vault")), Some(Overlap::Holds));
    assert_eq!(find(&beside), None);
}

#[test]
fn reach_decides_what_is_open_inside_a_folder() {
    let home = TemporaryHome::new();
    let top = home.create_folder("top");
    let child = home.create_folder("top/child");
    let grandchild = home.create_folder("top/child/grandchild");
    for (reach, expected) in [
        (Reach::Exact, [Some(Overlap::Same), None, None]),
        (
            Reach::DirectContents,
            [Some(Overlap::Same), Some(Overlap::DirectlyInside), None],
        ),
        (
            Reach::Subtree,
            [
                Some(Overlap::Same),
                Some(Overlap::Inside),
                Some(Overlap::Inside),
            ],
        ),
    ] {
        let folder = protect(top.clone(), reach);
        let paths = [&top, &child, &grandchild];
        assert_eq!(
            paths.map(|path| folder.find_overlap_by_path(&compare(path), &compare(path))),
            expected
        );
        assert_eq!(
            paths.map(|path| find_under_another_name(&folder, path)),
            expected
        );
    }
}

#[test]
fn another_name_of_the_target_of_a_protected_link_is_recognised() {
    let home = TemporaryHome::new();
    let real = home.create_folder("dotfiles/browser");
    let link = home.path("browser");
    link_to_folder(&real, &link);
    let folder = protect(link, Reach::Subtree);
    assert_eq!(find_under_another_name(&folder, &real), Some(Overlap::Same));
}
