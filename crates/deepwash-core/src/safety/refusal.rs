use std::io;
use std::path::{Path, PathBuf};

use super::Overlap;
use crate::model::{Tool, WhyNotAvailable};
use crate::sanitize::clean_text;

#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    #[error("'{}' is not available: {}", clean(.label), clean(.reason))]
    NotAvailable { label: String, reason: String },
    #[error(
        "'{}' went through the wrong check. This is a defect in Deepwash, please report it",
        clean(.label)
    )]
    WrongTarget { label: String },
    #[error("'{}' is not a full path. Deepwash only removes what it can locate exactly. Give its full path", show(.path))]
    NotAbsolute { path: PathBuf },
    #[error("'{}' contains '..', so it may lead somewhere else. Give its full path without '..'", show(.path))]
    Traversal { path: PathBuf },
    #[error("'{}' contains a control character. Rename it, then scan again", show(.path))]
    ControlCharacter { path: PathBuf },
    #[error("'{}' {problem}, so Windows may read it as something else. Rename it or give its ordinary path, then scan again", show(.path))]
    AmbiguousName {
        path: PathBuf,
        problem: &'static str,
    },
    #[error(
        "the folder holding '{}' cannot be reached: {source}. Check that it still exists and that you can open it",
        show(.path)
    )]
    UnresolvedParent { path: PathBuf, source: io::Error },
    #[error("'{}' cannot be read: {source}. Check that you can open it", show(.path))]
    Unreadable { path: PathBuf, source: io::Error },
    #[error("'{}' no longer exists", show(.path))]
    Gone { path: PathBuf },
    #[error(
        "'{}' is a link that its folder does not list under this name. Scan again",
        show(.path)
    )]
    UnlistedLink { path: PathBuf },
    #[error(
        "{}, which Deepwash never removes. {}",
        place(.path, .folder, *.overlap),
        advise(*.overlap)
    )]
    Protected {
        path: PathBuf,
        folder: PathBuf,
        overlap: Overlap,
    },
    #[error(
        "'{}' is on a network share, which may be another name of a protected folder. Clean it on the computer that holds it",
        show(.path)
    )]
    OtherShare { path: PathBuf },
    #[error(
        "the scanned folder '{}' cannot be reached: {source}. Check that it still exists and that you can open it",
        show(.root)
    )]
    UnresolvedRoot { root: PathBuf, source: io::Error },
    #[error("'{}' is not inside the scanned folder '{}'. Scan the folder that holds it", show(.path), show(.root))]
    OutsideRoot { path: PathBuf, root: PathBuf },
    #[error("'{}' is no longer what the scan found. Scan again to see its new content", show(.path))]
    Replaced { path: PathBuf },
    #[error(
        "another filesystem is mounted at '{}', so '{}' was left alone. Unmount it first",
        show(.mount),
        show(.path)
    )]
    MountInside { path: PathBuf, mount: PathBuf },
    #[error(
        "'{}' shows another folder, '{}', because that one is mounted there, so the command that cleans it was not run. Unmount it first",
        show(.path),
        show(.folder)
    )]
    ShowsAnotherFolder { path: PathBuf, folder: PathBuf },
    #[error(
        "'{}' is another filesystem or a snapshot, so '{}' that holds it was left alone. Remove it with the program that made it, then scan again",
        show(.folder),
        show(.path)
    )]
    OtherFilesystemInside { path: PathBuf, folder: PathBuf },
    #[error(
        "'{}' was left alone, because the mounted filesystems cannot be listed: {source}. Try again",
        show(.path)
    )]
    UnknownMounts { path: PathBuf, source: io::Error },
    #[error(
        "'{}' was left alone, because this system does not let Deepwash keep out of a filesystem mounted during the removal. Use Linux 5.6 or later, and allow the 'openat2' call if it runs in a container",
        show(.path)
    )]
    NoMountProtection { path: PathBuf },
    #[error("'{}' belongs to another user. Ask its owner to remove it", show(.path))]
    NotOwner { path: PathBuf },
    #[error("the owner of '{}' cannot be determined, so it may not be yours. Check that you can read its permissions", show(.path))]
    UndeterminedOwner { path: PathBuf },
    #[error(
        "'{}' is neither an ordinary file, a folder nor a link, so another program may manage it. Stop that program, then scan again",
        show(.path)
    )]
    UnknownKind { path: PathBuf },
    #[error(
        "'{}' is not a folder, so it has no contents to remove. Scan again to see what it is now",
        show(.path)
    )]
    NotAFolder { path: PathBuf },
    #[error(
        "'{}' was left alone, because no check is registered for {tool:?}. This is a defect in Deepwash, please report it",
        show(.path)
    )]
    NoGuard { path: PathBuf, tool: Tool },
    #[error(
        "'{}' names no folder that could be compared with your keep list, so it was not run. This is a defect in Deepwash, please report it",
        clean(.label)
    )]
    NoFolder { label: String },
    #[error(
        "'{}' was left alone, because '{}' would go too: {reason}. If it must go, remove it yourself",
        clean(.label),
        clean(.name)
    )]
    NeededPackage {
        label: String,
        name: String,
        reason: &'static str,
    },
    #[error("'{}' was left alone: {}", clean(.label), clean(.reason))]
    Guard { label: String, reason: String },
    #[error(
        "{}, which is in your keep list. {}",
        place(.path, .folder, *.overlap),
        advise_about_a_kept_folder(*.overlap)
    )]
    Kept {
        path: PathBuf,
        folder: PathBuf,
        overlap: Overlap,
    },
    #[error(
        "'{}' is outside '{}', the only folder DEEPWASH_SANDBOX allows. Unset it to work elsewhere",
        clean(.label),
        show(.sandbox)
    )]
    OutsideSandbox { label: String, sandbox: PathBuf },
    #[error("'{}' is running. Stop it first, then scan again", clean(.label))]
    Running { label: String },
    #[error("'{}' ran again after the scan, or was replaced. Scan again", clean(.label))]
    RanSinceTheScan { label: String },
    #[error(
        "the engine does not say when '{}' stopped, so it may have run after the scan. If it must go, remove it yourself",
        clean(.label)
    )]
    LastRunUnknown { label: String },
    #[error(
        "something uses '{}' now, or still does. Remove what uses it first, then scan again",
        clean(.label)
    )]
    InUse { label: String },
    #[error(
        "it is no longer certain that nothing else uses '{}'. Scan again",
        clean(.label)
    )]
    UseUnclear { label: String },
    #[error("the container engine is already removing '{}'", clean(.label))]
    BeingRemoved { label: String },
    #[error("'{}' no longer exists in the container engine", clean(.label))]
    EngineObjectGone { label: String },
    #[error(
        "the container engine does not list '{}' any more: it is gone, or something was built on it since. Scan again",
        clean(.label)
    )]
    NoLongerListed { label: String },
    #[error(
        "'{}' is no longer what the scan found in the container engine. Scan again",
        clean(.label)
    )]
    EngineObjectReplaced { label: String },
    #[error(
        "'{}' has another name, '{}', which the scan did not find, so it was left alone. Scan again, and if this comes back, remove that name with the program of the engine",
        clean(.label),
        clean(.digest)
    )]
    UnshownDigest { label: String, digest: String },
    #[error(
        "another container engine took the place of the one that '{}' was found in. Scan again",
        clean(.label)
    )]
    EngineReplaced { label: String },
    #[error(
        "the container engine does not say which one it is, so '{}' was left alone. Scan again",
        clean(.label)
    )]
    EngineNotIdentified { label: String },
    #[error(
        "the container engine gave no usable state for '{}', so it was left alone. Scan again",
        clean(.label)
    )]
    UnexpectedState { label: String },
    #[error(
        "the age of the build cache '{}' cannot be told, because the engine does not say its time or its clock was changed, so it was left alone. Scan again",
        clean(.label)
    )]
    CacheAgeUnknown { label: String },
}

impl Refusal {
    pub(super) fn describe(&self) -> WhyNotAvailable {
        let in_short = match self {
            Self::Kept { .. } => "kept",
            Self::Protected { .. } => "protected",
            Self::NotOwner { .. } => "not yours",
            Self::UndeterminedOwner { .. } => "unknown owner",
            Self::MountInside { .. }
            | Self::OtherFilesystemInside { .. }
            | Self::ShowsAnotherFolder { .. } => "holds a mount",
            Self::Unreadable { .. } | Self::UnresolvedParent { .. } => "cannot be read",
            _ => "not available",
        };
        WhyNotAvailable::new(self.to_string(), in_short)
    }
}

fn advise(overlap: Overlap) -> &'static str {
    match overlap {
        Overlap::Holds => "Choose folders inside it instead",
        Overlap::MayBe => {
            "Nobody can tell while that folder does not answer. Try again when it does"
        }
        Overlap::Same | Overlap::Inside | Overlap::DirectlyInside => {
            "If it must go, use your file manager for it"
        }
    }
}

fn advise_about_a_kept_folder(overlap: Overlap) -> &'static str {
    match overlap {
        Overlap::MayBe => advise(overlap),
        Overlap::Same | Overlap::Inside | Overlap::DirectlyInside | Overlap::Holds => {
            "Remove it from 'keep' in the settings file if it may go"
        }
    }
}

fn place(path: &Path, folder: &Path, overlap: Overlap) -> String {
    if path == folder && overlap == Overlap::Same {
        return format!("this is '{}'", show(path));
    }
    format!("'{}' {overlap} '{}'", show(path), show(folder))
}

fn show(path: &Path) -> String {
    clean_text(path.as_os_str())
}

fn clean(text: &str) -> String {
    clean_text(text.as_ref())
}
