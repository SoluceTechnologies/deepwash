use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStringExt;

use crate::platform::mounts::Mount;

pub(super) const MOUNT_TABLE: &str = "/proc/self/mountinfo";
const MOUNT_POINT_FIELD: usize = 4;
const END_OF_OPTIONAL_FIELDS: &[u8] = b"-";
const ESCAPE_LENGTH: usize = 4;

const AUTOMOUNT: &[u8] = b"autofs";
const NETWORK_FILESYSTEMS: [&[u8]; 18] = [
    b"9p",
    b"afs",
    b"beegfs",
    b"ceph",
    b"cifs",
    b"coda",
    b"glusterfs",
    b"gpfs",
    b"lustre",
    b"ncpfs",
    b"nfs",
    b"nfs4",
    b"orangefs",
    b"panfs",
    b"pvfs2",
    b"smb2",
    b"smb3",
    b"smbfs",
];

pub fn read_mounts() -> io::Result<Vec<Mount>> {
    parse_mount_table(&fs::read(MOUNT_TABLE)?)
}

fn parse_mount_table(table: &[u8]) -> io::Result<Vec<Mount>> {
    table
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| parse_mount(line).ok_or_else(|| unreadable_line_error(line)))
        .collect()
}

fn parse_mount(line: &[u8]) -> Option<Mount> {
    let mut fields = line.split(|byte| *byte == b' ');
    let mount_point = fields.nth(MOUNT_POINT_FIELD)?;
    fields.find(|field| *field == END_OF_OPTIONAL_FIELDS)?;
    let filesystem = fields.next()?;
    let _source = fields.next()?;
    let _filesystem_options = fields.next()?;
    mount_point.starts_with(b"/").then(|| Mount {
        path: OsString::from_vec(restore_escaped_bytes(mount_point)).into(),
        is_known_as_remote: is_remote_filesystem(filesystem),
        is_automount: filesystem == AUTOMOUNT,
    })
}

fn unreadable_line_error(line: &[u8]) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!(
            "{MOUNT_TABLE} has an unexpected line: {}",
            line.escape_ascii()
        ),
    )
}

pub(super) fn restore_escaped_bytes(field: &[u8]) -> Vec<u8> {
    let mut restored = Vec::with_capacity(field.len());
    let mut remaining = field;
    while let Some((first, rest)) = remaining.split_first() {
        if let Some(byte) = decode_octal_escape(remaining) {
            restored.push(byte);
            remaining = &remaining[ESCAPE_LENGTH..];
        } else {
            restored.push(*first);
            remaining = rest;
        }
    }
    restored
}

fn decode_octal_escape(text: &[u8]) -> Option<u8> {
    let digits = text.get(..ESCAPE_LENGTH)?.strip_prefix(b"\\")?;
    u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok()
}

pub(super) fn is_remote_filesystem(filesystem: &[u8]) -> bool {
    NETWORK_FILESYSTEMS.contains(&filesystem)
        || filesystem == AUTOMOUNT
        || filesystem == b"fuse"
        || filesystem.starts_with(b"fuse.")
}

#[cfg(test)]
mod tests;
