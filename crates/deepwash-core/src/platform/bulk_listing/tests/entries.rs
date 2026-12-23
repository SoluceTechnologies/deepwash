use super::fixtures::{EVERYTHING, FILE, ONLY_AN_ERROR, Returned, encode_entry, set_length};
use crate::platform::bulk_listing::attributes::{
    COMPLETE_COMMON_ATTRIBUTES, FILE_ATTRIBUTES, attribute,
};
use crate::platform::bulk_listing::entries::{BulkEntry, parse_entries};

const COMMON_GROUP_POSITION: usize = 4;
const NAME_OFFSET_POSITION: usize = 24;
const NAME_LENGTH_POSITION: usize = 28;
const DATA_LENGTH_POSITION: i32 = 100;
const FIXED_PART_OF_A_COMPLETE_ENTRY: i32 = 108;

fn overwrite(entry: &mut [u8], position: usize, value: i32) {
    entry[position..position + 4].copy_from_slice(&value.to_ne_bytes());
}

fn is_damaged(buffer: &[u8]) -> bool {
    parse_entries(buffer, 1).is_none()
}

#[test]
fn a_complete_entry_gives_its_name_and_every_attribute() {
    let buffer = encode_entry("file", &EVERYTHING);
    assert_eq!(
        parse_entries(&buffer, 1).unwrap(),
        [BulkEntry {
            name: b"file",
            attributes: Some(FILE),
        }]
    );
}

#[test]
fn entries_follow_each_other_up_to_the_announced_count() {
    let mut buffer = encode_entry("a", &EVERYTHING);
    buffer.extend(encode_entry("a-longer-name", &ONLY_AN_ERROR));
    buffer.extend(encode_entry("e\u{301}", &EVERYTHING));
    buffer.extend([0xff; 64]);
    let entries = parse_entries(&buffer, 3).unwrap();
    let names: Vec<_> = entries.iter().map(|entry| entry.name).collect();
    assert_eq!(
        names,
        [b"a".as_slice(), b"a-longer-name", "e\u{301}".as_bytes()]
    );
    assert!(parse_entries(&buffer, 4).is_none());
    assert!(parse_entries(&buffer, 0).unwrap().is_empty());
}

#[test]
fn the_last_entry_may_lack_its_padding() {
    let mut entry = encode_entry("file", &EVERYTHING);
    entry.truncate(FIXED_PART_OF_A_COMPLETE_ENTRY as usize + b"file\0".len());
    set_length(&mut entry, None);
    assert_eq!(parse_entries(&entry, 1).unwrap()[0].name, b"file");
}

#[test]
fn any_missing_attribute_leaves_the_name_alone() {
    let every_bit = |group: u32| {
        (0..u32::BITS)
            .map(|bit| 1 << bit)
            .filter(move |bit| group & bit != 0)
    };
    let always_there = attribute::NAME | attribute::RETURNED_ATTRIBUTES;
    let lacking_common =
        every_bit(COMPLETE_COMMON_ATTRIBUTES & !always_there).map(|bit| Returned {
            common: COMPLETE_COMMON_ATTRIBUTES & !bit,
            file: FILE_ATTRIBUTES,
        });
    let lacking_file = every_bit(FILE_ATTRIBUTES).map(|bit| Returned {
        common: COMPLETE_COMMON_ATTRIBUTES,
        file: FILE_ATTRIBUTES & !bit,
    });
    let incomplete: Vec<_> = lacking_common.chain(lacking_file).collect();
    assert_eq!(incomplete.len(), 10);
    for returned in incomplete {
        assert_eq!(
            parse_entries(&encode_entry("file", &returned), 1).unwrap(),
            [BulkEntry {
                name: b"file",
                attributes: None,
            }],
            "{:x} {:x}",
            returned.common,
            returned.file
        );
    }
}

#[test]
fn an_entry_with_an_error_keeps_its_name() {
    let with_attributes = Returned {
        common: COMPLETE_COMMON_ATTRIBUTES | attribute::ERROR,
        file: FILE_ATTRIBUTES,
    };
    for returned in [ONLY_AN_ERROR, with_attributes] {
        assert_eq!(
            parse_entries(&encode_entry("refused", &returned), 1).unwrap(),
            [BulkEntry {
                name: b"refused",
                attributes: None,
            }]
        );
    }
}

#[test]
fn an_entry_without_a_name_is_damaged() {
    let common = COMPLETE_COMMON_ATTRIBUTES & !attribute::NAME;
    let nameless = Returned {
        common,
        file: FILE_ATTRIBUTES,
    };
    assert!(is_damaged(&encode_entry("", &nameless)));

    let mut unannounced_name = encode_entry("file", &EVERYTHING);
    overwrite(
        &mut unannounced_name,
        COMMON_GROUP_POSITION,
        common.cast_signed(),
    );
    assert!(is_damaged(&unannounced_name));
}

#[test]
fn a_length_that_cannot_be_true_is_damaged() {
    let complete = encode_entry("file", &EVERYTHING);
    for length in [
        0,
        1,
        4,
        23,
        31,
        40,
        107,
        complete.len() as u32 + 1,
        u32::MAX,
    ] {
        let mut entry = complete.clone();
        set_length(&mut entry, Some(length));
        assert!(is_damaged(&entry), "{length}");
    }
}

#[test]
fn a_buffer_cut_anywhere_is_damaged() {
    let complete = encode_entry("file", &EVERYTHING);
    for end in 0..complete.len() {
        assert!(is_damaged(&complete[..end]), "{end}");
    }
}

#[test]
fn a_name_outside_the_entry_is_damaged() {
    let mut buffer = encode_entry("file", &EVERYTHING);
    let entry_bytes = buffer.len() as i32;
    buffer.extend(encode_entry("neighbour", &EVERYTHING));
    let position = NAME_OFFSET_POSITION as i32;
    for offset in [
        i32::MIN,
        -position - 1,
        -1,
        0,
        entry_bytes - position,
        entry_bytes,
        i32::MAX,
    ] {
        let mut damaged = buffer.clone();
        overwrite(&mut damaged, NAME_OFFSET_POSITION, offset);
        assert!(is_damaged(&damaged), "{offset}");
    }
}

#[test]
fn a_name_over_the_attributes_is_damaged() {
    let mut entry = encode_entry("file", &EVERYTHING);
    let offset = DATA_LENGTH_POSITION - NAME_OFFSET_POSITION as i32;
    let bytes_of_the_data_length = 3;
    overwrite(&mut entry, NAME_OFFSET_POSITION, offset);
    overwrite(&mut entry, NAME_LENGTH_POSITION, bytes_of_the_data_length);
    assert!(is_damaged(&entry));
}

#[test]
fn a_name_length_that_does_not_end_the_name_is_damaged() {
    for length in [0, 1, 4, 6, 13, 4096, -1] {
        let mut entry = encode_entry("file", &EVERYTHING);
        overwrite(&mut entry, NAME_LENGTH_POSITION, length);
        assert!(is_damaged(&entry), "{length}");
    }
}

#[test]
fn a_name_that_no_folder_can_hold_is_damaged() {
    for name in ["", "folder/file", "a\0b"] {
        assert!(is_damaged(&encode_entry(name, &EVERYTHING)), "{name:?}");
    }
}

#[test]
fn an_unaligned_entry_is_damaged() {
    let mut buffer = encode_entry("file", &EVERYTHING);
    buffer.extend([0; 4]);
    set_length(&mut buffer, None);
    buffer.extend(encode_entry("next", &EVERYTHING));
    assert!(parse_entries(&buffer, 1).is_some());
    assert!(parse_entries(&buffer, 2).is_none());
}

#[test]
fn a_buffer_at_any_address_is_read() {
    for shift in 0..8 {
        let mut shifted = vec![0; shift];
        shifted.extend(encode_entry("file", &EVERYTHING));
        let entries = parse_entries(&shifted[shift..], 1).unwrap();
        assert_eq!(entries[0].attributes, Some(FILE), "{shift}");
    }
}

#[test]
fn no_changed_byte_makes_the_reader_fail() {
    let mut buffer = encode_entry("file", &EVERYTHING);
    buffer.extend(encode_entry("refused", &ONLY_AN_ERROR));
    for position in 0..buffer.len() {
        for value in [0x00, 0x01, 0x7f, 0x80, 0xff] {
            let mut changed = buffer.clone();
            changed[position] = value;
            let entries = parse_entries(&changed, 2).unwrap_or_default();
            assert!(entries.iter().all(|entry| !entry.name.is_empty()));
        }
    }
}
