use std::ffi::{OsStr, OsString};
use std::iter;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::str;

use super::note::END_OF_A_NOTE;

const MOST_NAMES: u32 = 10_000;
const LONGEST_NAME: usize = 255;
const FIRST_BYTE_OF_A_CHARACTER: u8 = 0b1100_0000;
const INSIDE_A_CHARACTER: u8 = 0b1000_0000;

pub fn list_names(name: &OsStr) -> impl Iterator<Item = OsString> {
    let numbered = (2..=MOST_NAMES).map(|number| format!(".{number}"));
    let endings = iter::once(String::new()).chain(numbered);
    endings.map(|ending| add(name.as_bytes(), &ending))
}

fn add(name: &[u8], ending: &str) -> OsString {
    let room = LONGEST_NAME - END_OF_A_NOTE.len() - ending.len();
    let mut shortened = cut(name, room).to_vec();
    shortened.extend(ending.as_bytes());
    OsString::from_vec(shortened)
}

fn cut(name: &[u8], room: usize) -> &[u8] {
    if name.len() <= room {
        return name;
    }
    let is_text = str::from_utf8(name).is_ok();
    let is_start =
        |end: &usize| !is_text || name[*end] & FIRST_BYTE_OF_A_CHARACTER != INSIDE_A_CHARACTER;
    let end = (0..=room).rev().find(is_start).unwrap_or(room);
    &name[..end]
}

#[cfg(test)]
mod tests;
