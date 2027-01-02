use crate::applications::fields::clean_field;
use crate::model::Size;

const ALIGNMENT: usize = 8;
const NAME: &[u8] = b"appdata-name\0";
const VERSION: &[u8] = b"appdata-version\0";
const LARGEST_SIZE: u64 = 1 << 50;
const MEMBERS_BEFORE_THE_SIZE: usize = 3;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Deployment {
    pub name: Option<String>,
    pub version: Option<String>,
    pub origin: Option<String>,
    pub size: Size,
}

pub(super) fn read_deployment(content: &[u8]) -> Deployment {
    Deployment {
        name: find_text(content, NAME),
        version: find_text(content, VERSION),
        origin: read_text(content),
        size: read_size(content).map_or(Size::Unknown, Size::Estimated),
    }
}

fn find_text(content: &[u8], key: &[u8]) -> Option<String> {
    let place = content.windows(key.len()).position(|part| part == key)?;
    let value = (place + key.len()).next_multiple_of(ALIGNMENT);
    read_text(content.get(value..)?)
}

fn read_text(content: &[u8]) -> Option<String> {
    let text = content.split(|byte| *byte == 0).next()?;
    clean_field(std::str::from_utf8(text).ok()?)
}

fn read_size(content: &[u8]) -> Option<u64> {
    let width = match content.len() {
        0..=0xff => 1,
        0x100..=0xffff => 2,
        _ => 4,
    };
    let place = content.len().checked_sub(MEMBERS_BEFORE_THE_SIZE * width)?;
    let end = content.get(place..)?.get(..width)?;
    let end = end
        .iter()
        .rev()
        .fold(0, |sum, byte| (sum << 8) | usize::from(*byte));
    let place = end.next_multiple_of(ALIGNMENT);
    let size = content.get(place..)?.first_chunk()?;
    let size = u64::from_be_bytes(*size);
    (1..LARGEST_SIZE).contains(&size).then_some(size)
}
