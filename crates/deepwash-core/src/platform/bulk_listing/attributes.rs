pub mod attribute {
    pub const NAME: u32 = 0x0000_0001;
    pub const DEVICE: u32 = 0x0000_0002;
    pub const OBJECT_TYPE: u32 = 0x0000_0008;
    pub const CREATION_TIME: u32 = 0x0000_0200;
    pub const MODIFICATION_TIME: u32 = 0x0000_0400;
    pub const STATUS_CHANGE_TIME: u32 = 0x0000_0800;
    pub const OWNER: u32 = 0x0000_8000;
    pub const FLAGS: u32 = 0x0004_0000;
    pub const FILE_NUMBER: u32 = 0x0200_0000;
    pub const ERROR: u32 = 0x2000_0000;
    pub const RETURNED_ATTRIBUTES: u32 = 0x8000_0000;

    pub const FILE_LINK_COUNT: u32 = 0x0000_0001;
    pub const FILE_ALLOCATED_SIZE: u32 = 0x0000_0004;
    pub const FILE_DATA_LENGTH: u32 = 0x0000_0200;

    pub const COMPRESSED_FLAG: u32 = 0x0000_0020;
}

pub const COMMON_ATTRIBUTES: u32 = attribute::RETURNED_ATTRIBUTES
    | attribute::ERROR
    | attribute::NAME
    | attribute::DEVICE
    | attribute::OBJECT_TYPE
    | attribute::CREATION_TIME
    | attribute::MODIFICATION_TIME
    | attribute::STATUS_CHANGE_TIME
    | attribute::OWNER
    | attribute::FLAGS
    | attribute::FILE_NUMBER;
pub const COMPLETE_COMMON_ATTRIBUTES: u32 = COMMON_ATTRIBUTES & !attribute::ERROR;
pub const FILE_ATTRIBUTES: u32 =
    attribute::FILE_LINK_COUNT | attribute::FILE_ALLOCATED_SIZE | attribute::FILE_DATA_LENGTH;

pub const REGULAR_FILE: u32 = 1;
pub const LINK: u32 = 5;

const CONTENT_STORED_ELSEWHERE_FLAG: u32 = 0x4000_0000;
const OWNER_REPLACED_BY_THE_CALLER: u32 = 99;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub seconds: i64,
    pub nanoseconds: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BulkAttributes {
    pub device: i32,
    pub object_type: u32,
    pub created: Moment,
    pub modified: Moment,
    pub status_changed: Moment,
    pub owner: u32,
    pub flags: u32,
    pub file_number: u64,
    pub link_count: u32,
    pub allocated: u64,
    pub data_length: u64,
}

impl BulkAttributes {
    pub fn agree_with_a_direct_read(&self, folder_device: i32) -> bool {
        let sizes_need_a_direct_read = attribute::COMPRESSED_FLAG | CONTENT_STORED_ELSEWHERE_FLAG;
        matches!(self.object_type, REGULAR_FILE | LINK)
            && self.device == folder_device
            && self.flags & sizes_need_a_direct_read == 0
            && self.owner != OWNER_REPLACED_BY_THE_CALLER
    }
}
