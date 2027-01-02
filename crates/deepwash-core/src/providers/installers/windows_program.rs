use std::fs::File;

use super::reading::{read_at, read_long, read_short};

const PROGRAM: &[u8] = b"MZ";
const HEADER: &[u8] = b"PE\0\0";
const LENGTH_OF_THE_START: usize = 64;
const LENGTH_OF_THE_HEADER: usize = 24;
const LENGTH_OF_A_SECTION: usize = 40;
const MOST_SECTIONS: u16 = 96;
const WIX: &[u8] = b".wixburn";
const RESOURCES: &[u8] = b".rsrc\0\0\0";
const LONGEST_RESOURCES: u32 = 4 * 1024 * 1024;
const INNO_SETUP: &[u8] = b"rDlPtS\xcd\xe6\xd7\x7b\x0b\x2a";
const NULLSOFT: &[u8] = b"\xef\xbe\xad\xdeNullsoftInst";
const NULLSOFT_UNINSTALLER: u32 = 1;

struct Section<'header> {
    name: &'header [u8],
    length: u32,
    position: u32,
}

pub fn holds_the_mark_of_an_installer(file: &File) -> bool {
    find_mark(file).unwrap_or(false)
}

fn find_mark(file: &File) -> Option<bool> {
    let start = read_at(file, 0, LENGTH_OF_THE_START)?;
    if !start.starts_with(PROGRAM) {
        return Some(false);
    }
    let position = u64::from(read_long(&start, 60)?);
    let header = read_at(file, position, LENGTH_OF_THE_HEADER)?;
    let count = read_short(&header, 6).filter(|count| *count <= MOST_SECTIONS)?;
    if !header.starts_with(HEADER) {
        return Some(false);
    }
    let sections_start = LENGTH_OF_THE_HEADER as u64 + u64::from(read_short(&header, 20)?);
    let length = usize::from(count) * LENGTH_OF_A_SECTION;
    let table = read_at(file, position + sections_start, length)?;
    let sections = table
        .as_chunks::<LENGTH_OF_A_SECTION>()
        .0
        .iter()
        .map(|section| read_section(section.as_slice()));
    let sections = sections.collect::<Option<Vec<_>>>()?;
    Some(
        sections.iter().any(|section| section.name == WIX)
            || sections.iter().any(|section| is_of_inno(file, section))
            || is_of_nullsoft(file, &sections),
    )
}

fn read_section(row: &[u8]) -> Option<Section<'_>> {
    Some(Section {
        name: row.get(..8)?,
        length: read_long(row, 16)?,
        position: read_long(row, 20)?,
    })
}

fn is_of_inno(file: &File, section: &Section) -> bool {
    if section.name != RESOURCES || section.length > LONGEST_RESOURCES {
        return false;
    }
    let resources = read_at(file, section.position.into(), section.length as usize);
    resources.is_some_and(|resources| {
        let mut places = resources.windows(INNO_SETUP.len());
        places.any(|place| place == INNO_SETUP)
    })
}

fn is_of_nullsoft(file: &File, sections: &[Section]) -> bool {
    let ends = sections.iter().filter(|section| section.length > 0);
    let ends = ends.map(|section| u64::from(section.position) + u64::from(section.length));
    let after_the_program = ends.max().and_then(|end| read_at(file, end, 20));
    after_the_program.is_some_and(|data| {
        let is_an_uninstaller =
            read_long(&data, 0).is_none_or(|flags| flags & NULLSOFT_UNINSTALLER != 0);
        data[4..].starts_with(NULLSOFT) && !is_an_uninstaller
    })
}
