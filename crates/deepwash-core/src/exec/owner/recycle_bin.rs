use std::io;
use std::path::{Path, PathBuf};

use windows::Win32::UI::Shell::{
    SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW,
};
use windows::core::HSTRING;

use crate::exec::owner::offer::{NotOffered, OwnerOffer};
use crate::exec::owner::row::OwnerRow;
use crate::exec::owner::{OwnerError, OwnerFolders, OwnerTools};
use crate::model::{Size, Target};
use crate::platform::{BinContents, find_recycle_bin, measure_recycle_bin, run_with_the_shell};

const NAME: &str = "the Recycle Bin";

impl OwnerTools {
    pub(super) fn offer_the_recycle_bin(
        &self,
        row: &'static OwnerRow,
        folders: &OwnerFolders,
    ) -> Result<Vec<OwnerOffer>, NotOffered> {
        let place = find_recycle_bin(folders.home).filter(|place| place.exists());
        let place = place.ok_or(NotOffered::NothingToDo)?;
        let contents = look_into(&place).map_err(|error| NotOffered::Unknown(error.to_string()))?;
        if contents.items == 0 {
            return Err(NotOffered::NothingToDo);
        }
        Ok(vec![OwnerOffer {
            row,
            what_goes: vec![say_count(contents)],
            why_it_cannot_run: None,
            known_size: Some(Size::Estimated(contents.bytes)),
            target: Target::Owner {
                command: row.command,
                command_line: Vec::new(),
                passed_on: Vec::new(),
                extra: Vec::new(),
                also_changes: Vec::new(),
                place: Some(place),
                shown: Some(write_for_comparison(contents)),
            },
        }])
    }
}

pub fn empty_the_recycle_bin(tools: &OwnerTools, target: &Target) -> Result<Size, OwnerError> {
    let Target::Owner {
        place: Some(place),
        shown: Some(shown),
        ..
    } = target
    else {
        return Err(OwnerError::WrongTarget(NAME.into()));
    };
    let before = look_into(place).map_err(|error| OwnerError::NotStarted {
        program: NAME.into(),
        cause: error.to_string(),
    })?;
    if !tools.asks_the_system || write_for_comparison(before) != *shown {
        return Err(OwnerError::Changed);
    }
    let emptied = find_disk(place).map_or(Err(io::ErrorKind::NotFound.into()), |disk| {
        run_with_the_shell(|| empty(&disk))
    });
    emptied.map_err(|error| OwnerError::Lost {
        program: NAME.into(),
        cause: error.to_string(),
    })?;
    let left = look_into(place).map_or(0, |contents| contents.bytes);
    Ok(Size::Estimated(before.bytes.saturating_sub(left)))
}

#[allow(
    clippy::disallowed_methods,
    reason = "empties the Recycle Bin of this account, which the gate has cleared"
)]
fn empty(disk: &Path) -> io::Result<()> {
    let without_windows = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    unsafe { SHEmptyRecycleBinW(None, &HSTRING::from(disk), without_windows) }?;
    Ok(())
}

fn look_into(place: &Path) -> io::Result<BinContents> {
    let disk = find_disk(place).ok_or(io::ErrorKind::NotFound)?;
    measure_recycle_bin(&disk)
}

fn find_disk(place: &Path) -> Option<PathBuf> {
    place.parent().map(Path::to_path_buf)
}

fn say_count(contents: BinContents) -> String {
    let things = if contents.items == 1 {
        "thing"
    } else {
        "things"
    };
    format!("{} {things} that you removed earlier", contents.items)
}

fn write_for_comparison(contents: BinContents) -> String {
    format!("{} {}", contents.items, contents.bytes)
}
