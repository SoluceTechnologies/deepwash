use std::fs::File;

use super::reading::{read_at, read_long, read_short};

const END_MARK: &[u8] = b"PK\x05\x06";
const ENTRY_MARK: &[u8] = b"PK\x01\x02";
const LENGTH_OF_THE_END: usize = 22;
const LENGTH_OF_AN_ENTRY: usize = 46;
const LONGEST_COMMENT: usize = u16::MAX as usize;
pub const LONGEST_DIRECTORY: usize = 1024 * 1024;

struct Directory {
    position: u64,
    length: usize,
    count: u16,
}

pub fn list_names(file: &File, length: u64) -> Option<Vec<String>> {
    let directory = find_directory(file, length)?;
    let bytes = read_at(file, directory.position, directory.length)?;
    let mut rest = bytes.as_slice();
    let mut names = Vec::new();
    while !rest.is_empty() {
        let (name, after) = read_entry(rest)?;
        names.push(name);
        rest = after;
    }
    (names.len() == usize::from(directory.count)).then_some(names)
}

fn find_directory(file: &File, length: u64) -> Option<Directory> {
    let longest = LENGTH_OF_THE_END + LONGEST_COMMENT;
    let in_sight = usize::try_from(length).unwrap_or(longest).min(longest);
    let start = length - in_sight as u64;
    let tail = read_at(file, start, in_sight)?;
    let last = in_sight.checked_sub(LENGTH_OF_THE_END)?;
    let is_the_end = |position: &usize| {
        let after = &tail[*position..];
        let comment = read_short(after, 20).map(usize::from);
        after.starts_with(END_MARK) && comment == Some(last - position)
    };
    let found = (0..=last).rev().find(is_the_end)?;
    let end = &tail[found..];
    let is_on_one_disk = [4, 6].iter().all(|at| read_short(end, *at) == Some(0));
    let count = read_short(end, 10).filter(|count| read_short(end, 8) == Some(*count))?;
    let (size, position) = (read_long(end, 12)?, u64::from(read_long(end, 16)?));
    let directory = Directory {
        position,
        length: usize::try_from(size).ok()?,
        count,
    };
    let ends_there = position + u64::from(size) == start + found as u64;
    let is_short = directory.length <= LONGEST_DIRECTORY;
    (is_on_one_disk && ends_there && is_short).then_some(directory)
}

fn read_entry(bytes: &[u8]) -> Option<(String, &[u8])> {
    let lengths = [28, 30, 32].map(|at| read_short(bytes, at).map(usize::from));
    let [name_length, extra_length, comment_length] = lengths;
    let end_of_name = LENGTH_OF_AN_ENTRY + name_length?;
    let name = bytes.get(LENGTH_OF_AN_ENTRY..end_of_name)?;
    let after = bytes.get(end_of_name + extra_length? + comment_length?..)?;
    let name = String::from_utf8_lossy(name).into_owned();
    bytes.starts_with(ENTRY_MARK).then_some((name, after))
}
