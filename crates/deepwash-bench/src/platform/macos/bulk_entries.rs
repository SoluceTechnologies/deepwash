use std::io;
use std::os::fd::{AsRawFd, BorrowedFd};

const ENTRY_ERROR_ATTRIBUTE: u32 = 0x2000_0000;
const NO_OPTIONS: u64 = 0;

#[derive(Clone, Copy)]
pub struct AttributeSet {
    pub common: u32,
    pub file: u32,
}

pub const ALL_LISTING_ATTRIBUTES: AttributeSet = AttributeSet {
    common: libc::ATTR_CMN_RETURNED_ATTRS
        | ENTRY_ERROR_ATTRIBUTE
        | libc::ATTR_CMN_NAME
        | libc::ATTR_CMN_DEVID
        | libc::ATTR_CMN_OBJTYPE
        | libc::ATTR_CMN_CRTIME
        | libc::ATTR_CMN_MODTIME
        | libc::ATTR_CMN_OWNERID
        | libc::ATTR_CMN_FLAGS
        | libc::ATTR_CMN_FILEID,
    file: libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_ALLOCSIZE | libc::ATTR_FILE_DATALENGTH,
};

pub const NAME_AND_TYPE_ATTRIBUTES: AttributeSet = AttributeSet {
    common: libc::ATTR_CMN_RETURNED_ATTRS | libc::ATTR_CMN_NAME | libc::ATTR_CMN_OBJTYPE,
    file: 0,
};

pub fn read_bulk_entries(
    folder: BorrowedFd<'_>,
    attributes: AttributeSet,
    buffer: &mut [u8],
) -> io::Result<usize> {
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: attributes.common,
        volattr: 0,
        dirattr: 0,
        fileattr: attributes.file,
        forkattr: 0,
    };
    let count = unsafe {
        libc::getattrlistbulk(
            folder.as_raw_fd(),
            (&raw mut request).cast(),
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            NO_OPTIONS,
        )
    };
    usize::try_from(count).map_err(|_| io::Error::last_os_error())
}
