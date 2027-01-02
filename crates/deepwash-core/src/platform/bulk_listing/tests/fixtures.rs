use crate::platform::bulk_listing::attributes::{
    BulkAttributes, COMPLETE_COMMON_ATTRIBUTES, FILE_ATTRIBUTES, Moment, REGULAR_FILE, attribute,
};

pub const DEVICE: i32 = 16_777_234;
const LENGTH_BYTES: usize = 4;
const ENTRY_ALIGNMENT: usize = 8;
const TIME_BYTES: usize = 16;

pub const FILE: BulkAttributes = BulkAttributes {
    device: DEVICE,
    object_type: REGULAR_FILE,
    created: Moment {
        seconds: 1_700_000_001,
        nanoseconds: 11,
    },
    modified: Moment {
        seconds: 1_700_000_002,
        nanoseconds: 22,
    },
    status_changed: Moment {
        seconds: 1_700_000_003,
        nanoseconds: 33,
    },
    owner: 501,
    flags: 0,
    file_number: 0x0123_4567_89ab_cdef,
    link_count: 3,
    allocated: 8192,
    data_length: 5000,
};

pub struct Returned {
    pub common: u32,
    pub file: u32,
}

pub const EVERYTHING: Returned = Returned {
    common: COMPLETE_COMMON_ATTRIBUTES,
    file: FILE_ATTRIBUTES,
};
pub const ONLY_AN_ERROR: Returned = Returned {
    common: attribute::RETURNED_ATTRIBUTES | attribute::NAME | attribute::ERROR,
    file: 0,
};

pub fn encode_entry(name: &str, returned: &Returned) -> Vec<u8> {
    let after_name = encode_fields_after_name(returned);
    let mut entry = vec![0; LENGTH_BYTES];
    for group in [returned.common, 0, 0, returned.file, 0] {
        entry.extend(group.to_ne_bytes());
    }
    if returned.common & attribute::ERROR != 0 {
        entry.extend(13_u32.to_ne_bytes());
    }
    if returned.common & attribute::NAME != 0 {
        let name_offset = 8 + after_name.len();
        entry.extend((name_offset as i32).to_ne_bytes());
        entry.extend((name.len() as u32 + 1).to_ne_bytes());
    }
    entry.extend(after_name);
    entry.extend(name.as_bytes());
    entry.push(0);
    entry.resize(entry.len().next_multiple_of(ENTRY_ALIGNMENT), 0);
    set_length(&mut entry, None);
    entry
}

fn encode_fields_after_name(returned: &Returned) -> Vec<u8> {
    let common = [
        (attribute::DEVICE, FILE.device.to_ne_bytes().to_vec()),
        (
            attribute::OBJECT_TYPE,
            FILE.object_type.to_ne_bytes().to_vec(),
        ),
        (attribute::CREATION_TIME, encode_moment(FILE.created)),
        (attribute::MODIFICATION_TIME, encode_moment(FILE.modified)),
        (
            attribute::STATUS_CHANGE_TIME,
            encode_moment(FILE.status_changed),
        ),
        (attribute::OWNER, FILE.owner.to_ne_bytes().to_vec()),
        (attribute::FLAGS, FILE.flags.to_ne_bytes().to_vec()),
        (
            attribute::FILE_NUMBER,
            FILE.file_number.to_ne_bytes().to_vec(),
        ),
    ];
    let file = [
        (
            attribute::FILE_LINK_COUNT,
            FILE.link_count.to_ne_bytes().to_vec(),
        ),
        (
            attribute::FILE_ALLOCATED_SIZE,
            FILE.allocated.to_ne_bytes().to_vec(),
        ),
        (
            attribute::FILE_DATA_LENGTH,
            FILE.data_length.to_ne_bytes().to_vec(),
        ),
    ];
    let keep = |group: u32| move |(bit, _): &(u32, Vec<u8>)| group & bit != 0;
    common
        .into_iter()
        .filter(keep(returned.common))
        .chain(file.into_iter().filter(keep(returned.file)))
        .flat_map(|(_, bytes)| bytes)
        .collect()
}

fn encode_moment(moment: Moment) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(TIME_BYTES);
    bytes.extend(moment.seconds.to_ne_bytes());
    bytes.extend(moment.nanoseconds.to_ne_bytes());
    bytes
}

pub fn set_length(entry: &mut [u8], length: Option<u32>) {
    let length = length.unwrap_or(entry.len() as u32);
    entry[..LENGTH_BYTES].copy_from_slice(&length.to_ne_bytes());
}
