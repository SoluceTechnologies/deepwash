use crate::sanitize::clean_text;

const LONGEST_FIELD: usize = 300;
const NOTHING: [&str; 4] = ["", "-", "(none)", "None"];

pub(super) struct Entries<Entry> {
    pub read: Vec<Entry>,
    pub damaged: usize,
}

impl<Entry> Entries<Entry> {
    pub fn read_all<'a, Written: 'a>(
        written: impl Iterator<Item = Written>,
        read: impl Fn(Written) -> Option<Entry>,
    ) -> Self {
        let mut entries = Self {
            read: Vec::new(),
            damaged: 0,
        };
        for one in written {
            match read(one) {
                Some(entry) => entries.read.push(entry),
                None => entries.damaged += 1,
            }
        }
        entries
    }

    pub fn explain_damage(&self) -> Option<String> {
        match self.damaged {
            0 => None,
            1 => Some("One entry of its list cannot be read".into()),
            count => Some(format!("{count} entries of its list cannot be read")),
        }
    }
}

pub(super) fn clean_field(text: &str) -> Option<String> {
    let text = text.trim();
    if NOTHING.contains(&text) {
        return None;
    }
    let shortened: String = text.chars().take(LONGEST_FIELD).collect();
    Some(clean_text(shortened.as_ref()))
}

pub(super) fn split_columns<const COUNT: usize>(line: &str) -> Option<[&str; COUNT]> {
    let columns: Vec<&str> = line.split('\t').map(str::trim).collect();
    columns.try_into().ok()
}
