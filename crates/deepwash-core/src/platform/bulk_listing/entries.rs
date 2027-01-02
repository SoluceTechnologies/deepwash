use super::attributes::{
    BulkAttributes, COMPLETE_COMMON_ATTRIBUTES, FILE_ATTRIBUTES, Moment, attribute,
};

const ENTRY_ALIGNMENT: usize = 8;

#[derive(Debug, PartialEq, Eq)]
pub struct BulkEntry<'a> {
    pub name: &'a [u8],
    pub attributes: Option<BulkAttributes>,
}

pub fn parse_entries(buffer: &[u8], count: usize) -> Option<Vec<BulkEntry<'_>>> {
    let mut entries = Vec::new();
    let mut start: usize = 0;
    for _ in 0..count {
        if !start.is_multiple_of(ENTRY_ALIGNMENT) {
            return None;
        }
        let remaining = buffer.get(start..)?;
        let length = u32::from_ne_bytes(*remaining.first_chunk()?) as usize;
        entries.push(parse_entry(remaining.get(..length)?)?);
        start += length;
    }
    Some(entries)
}

fn parse_entry(entry: &[u8]) -> Option<BulkEntry<'_>> {
    let mut fields = Fields { entry, position: 0 };
    let _length = fields.read_u32()?;
    let common = fields.read_u32()?;
    let _volume = fields.read_u32()?;
    let _folder = fields.read_u32()?;
    let file = fields.read_u32()?;
    let _extended = fields.read_u32()?;
    if common & attribute::ERROR != 0 {
        let _error = fields.read_u32()?;
    }
    if common & attribute::NAME == 0 {
        return None;
    }
    let name_reference = fields.read_name_reference()?;
    let is_complete = common == COMPLETE_COMMON_ATTRIBUTES && file == FILE_ATTRIBUTES;
    let attributes = if is_complete {
        Some(fields.read_attributes()?)
    } else {
        None
    };
    Some(BulkEntry {
        name: fields.find_name(&name_reference)?,
        attributes,
    })
}

struct NameReference {
    start: usize,
    length: usize,
}

struct Fields<'a> {
    entry: &'a [u8],
    position: usize,
}

impl<'a> Fields<'a> {
    fn read_bytes<const SIZE: usize>(&mut self) -> Option<[u8; SIZE]> {
        let bytes = self.entry.get(self.position..)?.first_chunk()?;
        self.position += SIZE;
        Some(*bytes)
    }

    fn read_u32(&mut self) -> Option<u32> {
        self.read_bytes().map(u32::from_ne_bytes)
    }

    fn read_u64(&mut self) -> Option<u64> {
        self.read_bytes().map(u64::from_ne_bytes)
    }

    fn read_moment(&mut self) -> Option<Moment> {
        Some(Moment {
            seconds: self.read_u64()?.cast_signed(),
            nanoseconds: self.read_u64()?.cast_signed(),
        })
    }

    fn read_name_reference(&mut self) -> Option<NameReference> {
        let reference_start = self.position;
        let offset = self.read_u32()?.cast_signed();
        Some(NameReference {
            start: reference_start.checked_add_signed(offset as isize)?,
            length: self.read_u32()? as usize,
        })
    }

    fn read_attributes(&mut self) -> Option<BulkAttributes> {
        Some(BulkAttributes {
            device: self.read_u32()?.cast_signed(),
            object_type: self.read_u32()?,
            created: self.read_moment()?,
            modified: self.read_moment()?,
            status_changed: self.read_moment()?,
            owner: self.read_u32()?,
            flags: self.read_u32()?,
            file_number: self.read_u64()?,
            link_count: self.read_u32()?,
            allocated: self.read_u64()?,
            data_length: self.read_u64()?,
        })
    }

    fn find_name(&self, reference: &NameReference) -> Option<&'a [u8]> {
        if reference.start < self.position {
            return None;
        }
        let terminated_name = self.entry.get(reference.start..)?.get(..reference.length)?;
        let name = terminated_name.strip_suffix(&[0])?;
        let is_usable = !name.is_empty() && !name.contains(&0) && !name.contains(&b'/');
        is_usable.then_some(name)
    }
}
