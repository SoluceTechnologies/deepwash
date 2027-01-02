use super::classify;
use crate::platform::Kind;

const FOLDER: u32 = 0x10;
const REPARSE_POINT: u32 = 0x400;
const SYMBOLIC_LINK_TAG: u32 = 0xA000_000C;
const MOUNT_POINT_TAG: u32 = 0xA000_0003;
const CLOUD_TAG: u32 = 0x9000_001A;

#[test]
fn links_and_junctions_are_links() {
    for tag in [SYMBOLIC_LINK_TAG, MOUNT_POINT_TAG] {
        assert_eq!(classify(REPARSE_POINT, tag), Kind::Symlink);
        assert_eq!(classify(FOLDER | REPARSE_POINT, tag), Kind::Symlink);
    }
}

#[test]
fn folder_with_another_tag_is_never_entered() {
    assert_eq!(classify(FOLDER | REPARSE_POINT, CLOUD_TAG), Kind::Other);
}

#[test]
fn file_with_another_tag_stays_a_file() {
    assert_eq!(classify(REPARSE_POINT, CLOUD_TAG), Kind::File);
}

#[test]
fn tag_is_ignored_without_the_reparse_attribute() {
    assert_eq!(classify(FOLDER, SYMBOLIC_LINK_TAG), Kind::Dir);
    assert_eq!(classify(0, SYMBOLIC_LINK_TAG), Kind::File);
}
