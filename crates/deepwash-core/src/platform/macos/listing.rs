use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use rustix::fs::{CWD, Mode, StatFs, fstat, fstatfs, openat};
use rustix::io::Errno;

use super::mounts::read_text;
use crate::model::FileIdentity;
use crate::platform::bulk_listing::{
    BulkAttributes, BulkEntry, BulkOutcome, COMMON_ATTRIBUTES, FILE_ATTRIBUTES, LINK, attribute,
    visit_entries,
};
use crate::platform::paths::remove_trailing_separator;
use crate::platform::unix::{
    BLOCK_BYTES, FOLDER, describe_inside, is_my_identifier, is_too_long_for_one_call,
    keep_recorded_creation, list_folder_in_steps, list_one_by_one, to_system_time,
};
use crate::platform::{DirEntryMeta, Kind, Meta};

const FILESYSTEMS_WITH_A_BULK_LISTING: [&[u8]; 2] = [b"apfs", b"hfs"];
const REPLACED_OWNERS_OR_SEVERAL_LAYERS: u32 =
    (libc::MNT_IGNORE_OWNERSHIP | libc::MNT_UNION) as u32;
const LARGEST_REPORTED_LINK_COUNT: u32 = u16::MAX as u32;
const NO_OPTIONS: u64 = 0;

const _: () = {
    assert!(attribute::NAME == libc::ATTR_CMN_NAME);
    assert!(attribute::DEVICE == libc::ATTR_CMN_DEVID);
    assert!(attribute::OBJECT_TYPE == libc::ATTR_CMN_OBJTYPE);
    assert!(attribute::CREATION_TIME == libc::ATTR_CMN_CRTIME);
    assert!(attribute::MODIFICATION_TIME == libc::ATTR_CMN_MODTIME);
    assert!(attribute::STATUS_CHANGE_TIME == libc::ATTR_CMN_CHGTIME);
    assert!(attribute::OWNER == libc::ATTR_CMN_OWNERID);
    assert!(attribute::FLAGS == libc::ATTR_CMN_FLAGS);
    assert!(attribute::FILE_NUMBER == libc::ATTR_CMN_FILEID);
    assert!(attribute::RETURNED_ATTRIBUTES == libc::ATTR_CMN_RETURNED_ATTRS);
    assert!(attribute::FILE_LINK_COUNT == libc::ATTR_FILE_LINKCOUNT);
    assert!(attribute::FILE_ALLOCATED_SIZE == libc::ATTR_FILE_ALLOCSIZE);
    assert!(attribute::FILE_DATA_LENGTH == libc::ATTR_FILE_DATALENGTH);
    assert!(attribute::COMPRESSED_FLAG == libc::UF_COMPRESSED);
};

pub fn read_dir_meta(
    folder: &Path,
    each: &mut dyn FnMut(io::Result<DirEntryMeta>),
) -> io::Result<()> {
    if is_too_long_for_one_call(folder) {
        return list_folder_in_steps(folder, each);
    }
    let folder = remove_trailing_separator(folder);
    #[cfg(test)]
    let each: &mut dyn FnMut(io::Result<DirEntryMeta>) = &mut |entry| {
        if let Ok(entry) = &entry {
            crate::platform::questions::note_question(&folder.join(&entry.name));
        }
        each(entry);
    };
    let opened_folder = open_folder(&folder)?;
    if !has_trusted_bulk_listing(fstatfs(&opened_folder)) {
        return list_one_by_one(opened_folder, each);
    }
    match list_in_bulk(&opened_folder, each)? {
        BulkOutcome::Complete => Ok(()),
        BulkOutcome::NotStarted => list_one_by_one(open_folder(&folder)?, each),
    }
}

fn open_folder(folder: &Path) -> io::Result<File> {
    openat(CWD, folder, FOLDER, Mode::empty())
        .map(File::from)
        .map_err(|error| {
            let is_not_a_folder = fs::symlink_metadata(folder).is_ok_and(|status| !status.is_dir());
            if is_not_a_folder {
                io::ErrorKind::NotADirectory.into()
            } else {
                error.into()
            }
        })
}

fn has_trusted_bulk_listing(filesystem: Result<StatFs, Errno>) -> bool {
    filesystem.is_ok_and(|filesystem| {
        is_trusted_filesystem(&read_text(&filesystem.f_fstypename), filesystem.f_flags)
    })
}

fn is_trusted_filesystem(name: &[u8], flags: u32) -> bool {
    FILESYSTEMS_WITH_A_BULK_LISTING.contains(&name)
        && flags & REPLACED_OWNERS_OR_SEVERAL_LAYERS == 0
}

fn list_in_bulk(
    folder: &File,
    each: &mut dyn FnMut(io::Result<DirEntryMeta>),
) -> io::Result<BulkOutcome> {
    let folder_device = fstat(folder)?.st_dev;
    visit_entries(
        &mut |buffer| read_next_entries(folder, buffer),
        &mut |entry| each(describe_entry(folder, folder_device, &entry)),
    )
}

fn read_next_entries(folder: &File, buffer: &mut [u8]) -> io::Result<usize> {
    let mut request = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: COMMON_ATTRIBUTES,
        volattr: 0,
        dirattr: 0,
        fileattr: FILE_ATTRIBUTES,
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

fn describe_entry(
    folder: &File,
    folder_device: i32,
    entry: &BulkEntry,
) -> io::Result<DirEntryMeta> {
    let name = OsStr::from_bytes(entry.name);
    let listed = entry
        .attributes
        .filter(|attributes| attributes.agree_with_a_direct_read(folder_device))
        .and_then(|attributes| describe_attributes(&attributes));
    let meta = match listed {
        Some(meta) => meta,
        None => describe_inside(folder, name)?,
    };
    Ok(DirEntryMeta {
        name: name.to_os_string(),
        meta,
    })
}

fn describe_attributes(attributes: &BulkAttributes) -> Option<Meta> {
    let created = to_system_time(attributes.created.seconds, attributes.created.nanoseconds);
    let modified = to_system_time(attributes.modified.seconds, attributes.modified.nanoseconds);
    let status_changed = to_system_time(
        attributes.status_changed.seconds,
        attributes.status_changed.nanoseconds,
    );
    let blocks = attributes.allocated.div_ceil(BLOCK_BYTES);
    Some(Meta {
        identity: FileIdentity {
            volume: i64::from(attributes.device).cast_unsigned(),
            file: attributes.file_number.into(),
            created: created.and_then(keep_recorded_creation),
        },
        kind: if attributes.object_type == LINK {
            Kind::Symlink
        } else {
            Kind::File
        },
        allocated: Some(blocks.saturating_mul(BLOCK_BYTES)),
        len: attributes.data_length,
        links: Some(
            attributes
                .link_count
                .min(LARGEST_REPORTED_LINK_COUNT)
                .into(),
        ),
        modified: modified?,
        status_changed,
        owner_is_me: Some(is_my_identifier(attributes.owner)),
    })
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests change a folder inside their own temporary folder"
)]
mod tests;
