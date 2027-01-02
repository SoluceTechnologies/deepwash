use super::row::{OwnerQuestion, Reading};

const COLUMNS_OF_SNAPS: [&str; 6] = ["Name", "Version", "Rev", "Tracking", "Publisher", "Notes"];
const NOT_ACTIVE: &str = "disabled";
const MARK_OF_A_PACKAGE: &str = ".pkg.tar";
const LONGEST_SNAP_NAME: usize = 51;
const MOST_DIGITS: usize = 9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Going {
    pub extra: Vec<String>,
    pub shown: String,
}

pub(super) fn read_answer(reading: Reading, answer: &[u8]) -> Result<Vec<Going>, &'static str> {
    let text = str::from_utf8(answer).map_err(|_| "its answer is not valid text")?;
    match reading {
        Reading::OldPackages => Ok(read_old_packages(text)),
        Reading::OldSnapRevisions => read_old_snap_revisions(text),
    }
}

pub(super) fn accepts_values(question: Option<&OwnerQuestion>, values: &[String]) -> bool {
    match (question.map(|question| question.reading), values) {
        (Some(Reading::OldSnapRevisions), [name, revision]) => {
            is_snap_name(name) && read_revision(revision).is_some()
        }
        (Some(Reading::OldSnapRevisions), _) => false,
        (Some(Reading::OldPackages) | None, values) => values.is_empty(),
    }
}

fn read_old_packages(text: &str) -> Vec<Going> {
    let lines = text.lines().map(str::trim);
    let packages: Vec<&str> = lines
        .filter(|line| line.contains(MARK_OF_A_PACKAGE))
        .collect();
    if packages.is_empty() {
        return Vec::new();
    }
    vec![Going {
        extra: Vec::new(),
        shown: packages.join("\n"),
    }]
}

struct SnapRevision<'answer> {
    line: &'answer str,
    name: &'answer str,
    revision: u32,
    is_active: bool,
}

fn read_old_snap_revisions(text: &str) -> Result<Vec<Going>, &'static str> {
    let mut lines = text.lines().filter(|line| !line.trim().is_empty());
    let Some(title) = lines.next() else {
        return Ok(Vec::new());
    };
    if !title.split_whitespace().eq(COLUMNS_OF_SNAPS) {
        return Err("its answer has other columns than expected");
    }
    let revisions: Vec<SnapRevision> = lines.filter_map(read_snap_revision).collect();
    let find_active = |name: &str| {
        let mut active = revisions
            .iter()
            .filter(|other| other.is_active && other.name == name);
        active.next().filter(|_| active.next().is_none())
    };
    let old = revisions.iter().filter(|revision| !revision.is_active);
    let old = old.filter_map(|old| {
        let active = find_active(old.name).filter(|active| old.revision < active.revision)?;
        Some(Going {
            extra: vec![old.name.to_string(), old.revision.to_string()],
            shown: format!("{}\n{}", old.line, active.line),
        })
    });
    Ok(old.collect())
}

fn read_snap_revision(line: &str) -> Option<SnapRevision<'_>> {
    let columns: Vec<&str> = line.split_whitespace().collect();
    let [name, _, revision, _, _, notes] = columns[..] else {
        return None;
    };
    Some(SnapRevision {
        line,
        name: Some(name).filter(|name| is_snap_name(name))?,
        revision: read_revision(revision)?,
        is_active: !notes.split(',').any(|note| note == NOT_ACTIVE),
    })
}

pub(super) fn is_snap_name(text: &str) -> bool {
    let is_allowed = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit();
    let (name, instance) = text.split_once('_').unwrap_or((text, "only"));
    let mut words = name.split('-');
    text.len() <= LONGEST_SNAP_NAME
        && words.all(|word| !word.is_empty() && word.chars().all(is_allowed))
        && !instance.is_empty()
        && instance.chars().all(is_allowed)
}

pub(super) fn read_revision(text: &str) -> Option<u32> {
    let is_written_plainly = !text.is_empty()
        && text.len() <= MOST_DIGITS
        && !text.starts_with('0')
        && text.chars().all(|letter| letter.is_ascii_digit());
    text.parse().ok().filter(|_| is_written_plainly)
}
