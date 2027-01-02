const START: &[u8] = b"bplist00";
const LENGTH_OF_THE_END: usize = 32;
const KIND_NUMBER: u8 = 0x1;
const KIND_ASCII: u8 = 0x5;
const KIND_WIDE: u8 = 0x6;
const KIND_ARRAY: u8 = 0xA;
const KIND_DICTIONARY: u8 = 0xD;
const LENGTH_FOLLOWS: u8 = 0xF;

pub(super) fn is_binary(content: &[u8]) -> bool {
    content.starts_with(START)
}

pub(super) struct TopDictionary<'a> {
    list: BinaryList<'a>,
    names: &'a [u8],
    values: &'a [u8],
}

#[derive(Clone, Copy)]
struct BinaryList<'a> {
    content: &'a [u8],
    places: usize,
    place_width: usize,
    number_width: usize,
    object_count: usize,
}

impl<'a> TopDictionary<'a> {
    pub fn read(content: &'a [u8]) -> Option<Self> {
        let end = content.get(content.len().checked_sub(LENGTH_OF_THE_END)?..)?;
        let list = BinaryList {
            content,
            place_width: usize::from(end[6]),
            number_width: usize::from(end[7]),
            object_count: read_number(&end[8..16])?,
            places: read_number(&end[24..32])?,
        };
        let top = read_number(&end[16..24])?;
        let (kind, count, start) = list.open(top)?;
        let length = count.checked_mul(list.number_width)?;
        let middle = start.checked_add(length)?;
        (kind == KIND_DICTIONARY && list.number_width > 0).then_some(())?;
        Some(Self {
            list,
            names: content.get(start..middle)?,
            values: content.get(middle..middle.checked_add(length)?)?,
        })
    }

    pub fn find_text(&self, name: &str) -> Option<String> {
        self.list.read_text(self.find_value(name)?)
    }

    pub fn find_first_text(&self, name: &str) -> Option<String> {
        let (kind, count, start) = self.list.open(self.find_value(name)?)?;
        (kind == KIND_ARRAY && count > 0).then_some(())?;
        let first = self.list.take(start, self.list.number_width)?;
        self.list.read_text(read_number(first)?)
    }

    fn find_value(&self, name: &str) -> Option<usize> {
        let width = self.list.number_width;
        let mut pairs = self.names.chunks(width).zip(self.values.chunks(width));
        let (_, value) = pairs.find(|(found, _)| {
            read_number(found).is_some_and(|found| self.list.is_text(found, name))
        })?;
        read_number(value)
    }
}

impl<'a> BinaryList<'a> {
    fn open(self, object: usize) -> Option<(u8, usize, usize)> {
        (object < self.object_count).then_some(())?;
        let place = self
            .places
            .checked_add(object.checked_mul(self.place_width)?)?;
        let place = read_number(self.take(place, self.place_width)?)?;
        let mark = *self.content.get(place)?;
        let (kind, count, start) = (mark >> 4, mark & 0xF, place + 1);
        if count != LENGTH_FOLLOWS {
            return Some((kind, usize::from(count), start));
        }
        let mark = *self.content.get(start)?;
        let width = 1_usize << (mark & 0xF);
        let count = read_number(self.take(start + 1, width)?)?;
        (mark >> 4 == KIND_NUMBER).then_some((kind, count, start + 1 + width))
    }

    fn is_text(self, object: usize, text: &str) -> bool {
        let Some((kind, count, start)) = self.open(object) else {
            return false;
        };
        match kind {
            KIND_ASCII => self.take(start, count) == Some(text.as_bytes()),
            KIND_WIDE if count == text.encode_utf16().count() => {
                let wide = text.encode_utf16().flat_map(u16::to_be_bytes);
                let found = self.take(start, 2 * count);
                found.is_some_and(|found| found.iter().copied().eq(wide))
            }
            _ => false,
        }
    }

    fn read_text(self, object: usize) -> Option<String> {
        let (kind, count, start) = self.open(object)?;
        match kind {
            KIND_ASCII => String::from_utf8(self.take(start, count)?.to_vec()).ok(),
            KIND_WIDE => {
                let bytes = self.take(start, count.checked_mul(2)?)?;
                let units = bytes
                    .chunks(2)
                    .map(|pair| u16::from_be_bytes([pair[0], pair[1]]));
                String::from_utf16(&units.collect::<Vec<_>>()).ok()
            }
            _ => None,
        }
    }

    fn take(self, start: usize, length: usize) -> Option<&'a [u8]> {
        self.content.get(start..start.checked_add(length)?)
    }
}

fn read_number(bytes: &[u8]) -> Option<usize> {
    let (start, end) = bytes.split_at(bytes.len().saturating_sub(size_of::<u64>()));
    let is_small = start.iter().all(|byte| *byte == 0);
    let number = end
        .iter()
        .fold(0, |sum, byte| (sum << 8) | u64::from(*byte));
    usize::try_from(number).ok().filter(|_| is_small)
}
