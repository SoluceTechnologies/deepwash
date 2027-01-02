use std::ffi::{OsStr, OsString};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicI64, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use super::imprint::imprint;
use crate::model::{FileIdentity, Size};
use crate::platform::{DirEntryMeta, Kind};

const NO_DATE: i64 = i64::MIN;
const OWN_ENTRIES: u32 = 1;
const NO_IDENTITY: u64 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FolderId(pub(super) u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderState {
    Walking,
    Read,
    PartlyRead,
    Unreadable,
    MountPoint { is_remote: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderFacts {
    pub size: Size,
    pub files: u64,
    pub newest: Option<SystemTime>,
    pub state: FolderState,
    pub holds_shared_files: bool,
    pub imprint: u64,
}

#[derive(Default)]
pub struct OwnTotals {
    pub bytes: u64,
    pub files: u64,
    pub newest: Option<SystemTime>,
    pub imprint: u64,
}

impl OwnTotals {
    pub fn count_entry(&mut self, entry: &DirEntryMeta, bytes: u64) {
        self.bytes = self.bytes.saturating_add(bytes);
        self.imprint = self.imprint.wrapping_add(imprint(entry));
    }

    pub fn count_file(&mut self, entry: &DirEntryMeta, bytes: u64) {
        self.count_entry(entry, bytes);
        self.files += 1;
        if entry.meta.kind == Kind::File {
            self.newest = self.newest.max(Some(entry.meta.modified));
        }
    }
}

#[derive(Clone, Copy)]
#[repr(u8)]
pub enum Note {
    HasEnded = 1,
    SomethingIsMissing = 2,
    CannotBeListed = 4,
    HoldsSharedFiles = 8,
    IsMountPoint = 16,
    IsRemote = 32,
}

impl Note {
    const TOLD_TO_THE_PARENT: [Self; 2] = [Self::SomethingIsMissing, Self::HoldsSharedFiles];

    fn is_in(self, notes: u8) -> bool {
        notes & self as u8 != 0
    }
}

pub struct Node {
    pub name: Box<OsStr>,
    pub parent: Option<FolderId>,
    pub next_sibling: u32,
    pub first_subfolder: AtomicU32,
    unfinished_parts: AtomicU32,
    notes: AtomicU8,
    bytes: AtomicU64,
    files: AtomicU64,
    newest: AtomicI64,
    identity: u64,
    imprint: AtomicU64,
}

impl Node {
    pub fn new(name: OsString, parent: Option<FolderId>, bytes: u64) -> Self {
        Self {
            name: name.into_boxed_os_str(),
            parent,
            next_sibling: 0,
            first_subfolder: AtomicU32::new(0),
            unfinished_parts: AtomicU32::new(OWN_ENTRIES),
            notes: AtomicU8::new(0),
            bytes: AtomicU64::new(bytes),
            files: AtomicU64::new(0),
            newest: AtomicI64::new(NO_DATE),
            identity: NO_IDENTITY,
            imprint: AtomicU64::new(0),
        }
    }

    pub fn with_identity(self, identity: Option<&FileIdentity>) -> Self {
        Self {
            identity: identity.map_or(NO_IDENTITY, shorten_identity),
            ..self
        }
    }

    pub fn is_same(&self, identity: &FileIdentity) -> bool {
        self.identity == shorten_identity(identity)
    }

    pub fn new_mount_point(name: OsString, parent: FolderId, is_remote: bool) -> Self {
        let node = Self::new(name, Some(parent), 0);
        node.note(Note::IsMountPoint);
        if is_remote {
            node.note(Note::IsRemote);
        }
        node
    }

    pub fn add(&self, totals: &OwnTotals) {
        add_without_overflow(&self.bytes, totals.bytes);
        self.files.fetch_add(totals.files, Ordering::Relaxed);
        self.imprint.fetch_add(totals.imprint, Ordering::Relaxed);
        let newest = totals.newest.map_or(NO_DATE, count_nanoseconds);
        if newest > self.newest.load(Ordering::Relaxed) {
            self.newest.fetch_max(newest, Ordering::Relaxed);
        }
    }

    pub fn note(&self, note: Note) {
        self.notes.fetch_or(note as u8, Ordering::AcqRel);
    }

    pub fn note_late(&self, note: Note) -> bool {
        let notes_before = self.notes.fetch_or(note as u8, Ordering::AcqRel);
        Note::HasEnded.is_in(notes_before) && !note.is_in(notes_before)
    }

    pub fn expect_one_more_part(&self) {
        self.unfinished_parts.fetch_add(1, Ordering::Relaxed);
    }

    pub fn finish_one_part(&self) -> bool {
        let is_the_last = self.unfinished_parts.fetch_sub(1, Ordering::AcqRel) == 1;
        if is_the_last {
            self.note(Note::HasEnded);
        }
        is_the_last
    }

    pub fn tell(&self, parent: &Self) {
        let notes = self.notes.load(Ordering::Acquire);
        for note in Note::TOLD_TO_THE_PARENT {
            if note.is_in(notes) {
                parent.note(note);
            }
        }
    }

    pub fn read(&self) -> FolderFacts {
        let notes = self.notes.load(Ordering::Acquire);
        let state = read_state(notes);
        let bytes = self.bytes.load(Ordering::Relaxed);
        let size = match state {
            FolderState::Read => Size::Exact(bytes),
            FolderState::MountPoint { .. } => Size::Unknown,
            _ => Size::AtLeast(bytes),
        };
        FolderFacts {
            size,
            files: self.files.load(Ordering::Relaxed),
            newest: read_date(self.newest.load(Ordering::Relaxed)),
            state,
            holds_shared_files: Note::HoldsSharedFiles.is_in(notes),
            imprint: self.imprint.load(Ordering::Relaxed),
        }
    }
}

fn shorten_identity(identity: &FileIdentity) -> u64 {
    let mut hasher = DefaultHasher::new();
    identity.hash(&mut hasher);
    hasher.finish().max(NO_IDENTITY + 1)
}

fn add_without_overflow(total: &AtomicU64, bytes: u64) {
    let mut known = total.load(Ordering::Relaxed);
    while let Err(latest) = total.compare_exchange_weak(
        known,
        known.saturating_add(bytes),
        Ordering::Relaxed,
        Ordering::Relaxed,
    ) {
        known = latest;
    }
}

fn read_state(notes: u8) -> FolderState {
    if Note::IsMountPoint.is_in(notes) {
        FolderState::MountPoint {
            is_remote: Note::IsRemote.is_in(notes),
        }
    } else if !Note::HasEnded.is_in(notes) {
        FolderState::Walking
    } else if Note::CannotBeListed.is_in(notes) {
        FolderState::Unreadable
    } else if Note::SomethingIsMissing.is_in(notes) {
        FolderState::PartlyRead
    } else {
        FolderState::Read
    }
}

fn count_nanoseconds(date: SystemTime) -> i64 {
    match date.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_nanos()).unwrap_or(i64::MAX),
        Err(before) => i64::try_from(before.duration().as_nanos())
            .map_or(NO_DATE + 1, |nanoseconds| -nanoseconds),
    }
}

fn read_date(nanoseconds: i64) -> Option<SystemTime> {
    if nanoseconds == NO_DATE {
        return None;
    }
    let distance = Duration::from_nanos(nanoseconds.unsigned_abs());
    if nanoseconds < 0 {
        SystemTime::UNIX_EPOCH.checked_sub(distance)
    } else {
        SystemTime::UNIX_EPOCH.checked_add(distance)
    }
}
