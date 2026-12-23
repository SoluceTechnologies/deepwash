use std::fs::File;
use std::io;

use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_TAG_INFO, FILE_BASIC_INFO, FILE_ID_INFO, FILE_INFO_BY_HANDLE_CLASS,
    FILE_STANDARD_INFO, FileAttributeTagInfo, FileBasicInfo, FileIdInfo, FileStandardInfo,
    GetFileInformationByHandleEx,
};

use super::handle::borrow_handle;
use super::reparse::{classify, is_reparse_point};
use crate::platform::Kind;

pub fn read_basic_information(file: &File) -> io::Result<FILE_BASIC_INFO> {
    unsafe { read_information(file, FileBasicInfo) }
}

pub fn read_standard_information(file: &File) -> io::Result<FILE_STANDARD_INFO> {
    unsafe { read_information(file, FileStandardInfo) }
}

pub fn read_identifiers(file: &File) -> io::Result<FILE_ID_INFO> {
    unsafe { read_information(file, FileIdInfo) }
}

pub fn read_kind(file: &File, attributes: u32) -> io::Result<Kind> {
    if !is_reparse_point(attributes) {
        return Ok(classify(attributes, 0));
    }
    let tagged: FILE_ATTRIBUTE_TAG_INFO = unsafe { read_information(file, FileAttributeTagInfo) }?;
    Ok(classify(tagged.FileAttributes, tagged.ReparseTag))
}

unsafe fn read_information<Information: Default>(
    file: &File,
    class: FILE_INFO_BY_HANDLE_CLASS,
) -> io::Result<Information> {
    let mut information = Information::default();
    unsafe {
        GetFileInformationByHandleEx(
            borrow_handle(file),
            class,
            (&raw mut information).cast(),
            size_of::<Information>() as u32,
        )
    }?;
    Ok(information)
}
