use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::locking::lock;
use crate::exec::replace_private_file;
use crate::model::{Size, Tool};
use crate::platform::{
    Dirs, Kind, Meta, can_hold_my_cache, metadata, open_ordinary_file, resolve_path,
};

const FILE_NAME: &str = "last_totals.json";
const VERSION: u32 = 1;
static CHANGING: Mutex<()> = Mutex::new(());
const MOST_BYTES: u64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastTotals {
    pub tool: Tool,
    pub size: Size,
    pub at: SystemTime,
}

#[derive(Serialize, Deserialize)]
struct StoredFile {
    version: u32,
    totals: Vec<StoredTotal>,
}

#[derive(Serialize, Deserialize)]
struct StoredTotal {
    tool: String,
    size: StoredSize,
    at: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredSize {
    Exact(u64),
    AtLeast(u64),
    Estimated(u64),
}

pub fn load_totals(dirs: &Dirs) -> Vec<LastTotals> {
    read_file(&locate_totals(dirs), SystemTime::now()).unwrap_or_default()
}

pub fn save_totals(dirs: &Dirs, totals: &[LastTotals]) -> io::Result<()> {
    save_when_mine(dirs, totals, can_hold_my_cache)
}

pub fn remember_total(dirs: &Dirs, total: LastTotals) -> io::Result<()> {
    let _alone = lock(&CHANGING);
    let mut totals = load_totals(dirs);
    totals.retain(|known| known.tool != total.tool);
    totals.push(total);
    save_totals(dirs, &totals)
}

pub fn forget_total(dirs: &Dirs, tool: Tool) -> io::Result<()> {
    let _alone = lock(&CHANGING);
    let mut totals = load_totals(dirs);
    if !totals.iter().any(|total| total.tool == tool) {
        return Ok(());
    }
    totals.retain(|total| total.tool != tool);
    save_totals(dirs, &totals)
}

fn save_when_mine(
    dirs: &Dirs,
    totals: &[LastTotals],
    is_mine: impl Fn(&Path) -> bool,
) -> io::Result<()> {
    let mut places = dirs.cache.ancestors();
    let place = places.find(|place| place.exists());
    let is_mine_behind_links =
        |place: &Path| is_mine(place) && resolve_path(place).is_ok_and(|real| is_mine(&real));
    if !place.is_some_and(is_mine_behind_links) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the cache folder belongs to another account",
        ));
    }
    let stored = StoredFile {
        version: VERSION,
        totals: totals.iter().filter_map(StoredTotal::describe).collect(),
    };
    let contents = serde_json::to_vec(&stored)?;
    replace_private_file(dirs, &locate_totals(dirs), &contents).map_err(io::Error::other)
}

pub(crate) fn locate_totals(dirs: &Dirs) -> PathBuf {
    dirs.cache.join(FILE_NAME)
}

fn read_file(file: &Path, now: SystemTime) -> Option<Vec<LastTotals>> {
    if !is_trusted(&metadata(file).ok()?) {
        return None;
    }
    let mut contents = Vec::new();
    let mut opened = open_ordinary_file(file).ok()?.take(MOST_BYTES);
    opened.read_to_end(&mut contents).ok()?;
    let stored: StoredFile = serde_json::from_slice(&contents).ok()?;
    let totals = stored.totals.iter().filter_map(|total| total.read(now));
    (stored.version == VERSION).then(|| totals.collect())
}

fn is_trusted(found: &Meta) -> bool {
    found.kind == Kind::File && found.owner_is_me == Some(true) && found.len <= MOST_BYTES
}

impl StoredTotal {
    fn describe(total: &LastTotals) -> Option<Self> {
        if !total.size.tells_something() {
            return None;
        }
        let size = match total.size {
            Size::Exact(bytes) => StoredSize::Exact(bytes),
            Size::AtLeast(bytes) => StoredSize::AtLeast(bytes),
            Size::Estimated(bytes) => StoredSize::Estimated(bytes),
            Size::Unknown => return None,
        };
        let since_1970 = total.at.duration_since(UNIX_EPOCH).ok()?;
        Some(Self {
            tool: total.tool.name().into(),
            size,
            at: u64::try_from(since_1970.as_millis()).ok()?,
        })
    }

    fn read(&self, now: SystemTime) -> Option<LastTotals> {
        let mut tools = Tool::ALL.into_iter();
        let at = UNIX_EPOCH.checked_add(Duration::from_millis(self.at))?;
        let total = LastTotals {
            tool: tools.find(|tool| tool.name() == self.tool)?,
            size: match self.size {
                StoredSize::Exact(bytes) => Size::Exact(bytes),
                StoredSize::AtLeast(bytes) => Size::AtLeast(bytes),
                StoredSize::Estimated(bytes) => Size::Estimated(bytes),
            },
            at,
        };
        (at <= now).then_some(total)
    }
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace files inside their own temporary folder"
)]
mod tests;
