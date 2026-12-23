use super::fixtures::{DEVICE, FILE};

use crate::platform::bulk_listing::attributes::{BulkAttributes, LINK, REGULAR_FILE};

const HIDDEN: u32 = 0x8000;
const FOLDER: u32 = 2;

fn is_trusted(attributes: BulkAttributes) -> bool {
    attributes.agree_with_a_direct_read(DEVICE)
}

#[test]
fn files_and_links_are_described_by_the_listing() {
    for object_type in [REGULAR_FILE, LINK] {
        assert!(is_trusted(BulkAttributes {
            object_type,
            flags: HIDDEN,
            ..FILE
        }));
    }
}

#[test]
fn folders_and_rare_kinds_are_read_directly() {
    for object_type in (0..=10).filter(|kind| ![REGULAR_FILE, LINK].contains(kind)) {
        assert!(
            !is_trusted(BulkAttributes {
                object_type,
                ..FILE
            }),
            "{object_type}"
        );
    }
    assert!(!is_trusted(BulkAttributes {
        object_type: FOLDER,
        ..FILE
    }));
}

#[test]
fn compressed_and_remote_contents_are_read_directly() {
    for flags in [0x20, 0x4000_0000, 0x20 | HIDDEN] {
        assert!(!is_trusted(BulkAttributes { flags, ..FILE }), "{flags:x}");
    }
}

#[test]
fn an_entry_of_another_filesystem_is_read_directly() {
    assert!(!FILE.agree_with_a_direct_read(DEVICE + 1));
}

#[test]
fn an_owner_that_the_system_replaces_is_read_directly() {
    assert!(!is_trusted(BulkAttributes { owner: 99, ..FILE }));
}
