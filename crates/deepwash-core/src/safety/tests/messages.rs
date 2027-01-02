use std::collections::HashSet;
use std::io;
use std::mem::discriminant;
use std::path::PathBuf;

use crate::model::Tool;
use crate::safety::Refusal;
use crate::safety::forbidden_folder::Overlap;

const VARIANTS: usize = 44;
const NOTHING_TO_DO: &str = "";

fn name_expected_advice(refusal: &Refusal) -> &'static str {
    match refusal {
        Refusal::Gone { .. }
        | Refusal::EngineObjectGone { .. }
        | Refusal::BeingRemoved { .. }
        | Refusal::NotAvailable { .. }
        | Refusal::Guard { .. } => NOTHING_TO_DO,
        Refusal::WrongTarget { .. } | Refusal::NoGuard { .. } | Refusal::NoFolder { .. } => {
            "please report it"
        }
        Refusal::NotAbsolute { .. } => "Give its full path",
        Refusal::Traversal { .. } => "Give its full path without '..'",
        Refusal::ControlCharacter { .. } => "Rename it, then scan again",
        Refusal::AmbiguousName { .. } => "Rename it or give its ordinary path, then scan again",
        Refusal::UnresolvedParent { .. } | Refusal::UnresolvedRoot { .. } => {
            "Check that it still exists and that you can open it"
        }
        Refusal::Unreadable { .. } => "Check that you can open it",
        Refusal::UnlistedLink { .. }
        | Refusal::EngineObjectReplaced { .. }
        | Refusal::NoLongerListed { .. }
        | Refusal::UnexpectedState { .. }
        | Refusal::RanSinceTheScan { .. }
        | Refusal::UseUnclear { .. }
        | Refusal::EngineReplaced { .. }
        | Refusal::EngineNotIdentified { .. }
        | Refusal::CacheAgeUnknown { .. } => "Scan again",
        Refusal::OtherFilesystemInside { .. } => {
            "Remove it with the program that made it, then scan again"
        }
        Refusal::Protected {
            overlap: Overlap::Holds,
            ..
        } => "Choose folders inside it instead",
        Refusal::Protected {
            overlap: Overlap::MayBe,
            ..
        }
        | Refusal::Kept {
            overlap: Overlap::MayBe,
            ..
        } => "Try again when it does",
        Refusal::Protected { .. } => "If it must go, use your file manager for it",
        Refusal::LastRunUnknown { .. } | Refusal::NeededPackage { .. } => {
            "If it must go, remove it yourself"
        }
        Refusal::UnshownDigest { .. } => "remove that name with the program of the engine",
        Refusal::UnknownMounts { .. } => "Try again",
        Refusal::NoMountProtection { .. } => "allow the 'openat2' call if it runs in a container",
        Refusal::OtherShare { .. } => "Clean it on the computer that holds it",
        Refusal::OutsideRoot { .. } => "Scan the folder that holds it",
        Refusal::Replaced { .. } => "Scan again to see its new content",
        Refusal::MountInside { .. } | Refusal::ShowsAnotherFolder { .. } => "Unmount it first",
        Refusal::NotOwner { .. } => "Ask its owner to remove it",
        Refusal::UndeterminedOwner { .. } => "Check that you can read its permissions",
        Refusal::UnknownKind { .. } => "Stop that program, then scan again",
        Refusal::NotAFolder { .. } => "Scan again to see what it is now",
        Refusal::Kept { .. } => "Remove it from 'keep' in the settings file if it may go",
        Refusal::OutsideSandbox { .. } => "Unset it to work elsewhere",
        Refusal::InUse { .. } => "Remove what uses it first, then scan again",
        Refusal::Running { .. } => "Stop it first, then scan again",
    }
}

fn list_refusals_about_a_path() -> Vec<Refusal> {
    let path = || PathBuf::from("/work/app/target");
    let source = || io::Error::other("denied");
    vec![
        Refusal::NotAbsolute { path: path() },
        Refusal::Traversal { path: path() },
        Refusal::ControlCharacter { path: path() },
        Refusal::AmbiguousName {
            path: path(),
            problem: "has a problem",
        },
        Refusal::UnresolvedParent {
            path: path(),
            source: source(),
        },
        Refusal::Unreadable {
            path: path(),
            source: source(),
        },
        Refusal::Gone { path: path() },
        Refusal::UnlistedLink { path: path() },
        Refusal::OtherShare { path: path() },
        Refusal::UnresolvedRoot {
            root: path(),
            source: source(),
        },
        Refusal::OutsideRoot {
            path: path(),
            root: "/work/other".into(),
        },
        Refusal::Replaced { path: path() },
        Refusal::MountInside {
            path: path(),
            mount: "/work/app/target/disk".into(),
        },
        Refusal::ShowsAnotherFolder {
            path: path(),
            folder: "/work/documents".into(),
        },
        Refusal::OtherFilesystemInside {
            path: path(),
            folder: "/work/app/target/snapshot".into(),
        },
        Refusal::NotOwner { path: path() },
        Refusal::UndeterminedOwner { path: path() },
        Refusal::UnknownKind { path: path() },
        Refusal::NotAFolder { path: path() },
        Refusal::NoMountProtection { path: path() },
        Refusal::UnknownMounts {
            path: path(),
            source: std::io::Error::other("busy"),
        },
        Refusal::NeededPackage {
            label: "app".into(),
            name: "base".into(),
            reason: "the system needs it",
        },
        Refusal::NoGuard {
            path: path(),
            tool: Tool::Purge,
        },
    ]
}

fn list_refusals_with_an_overlap() -> Vec<Refusal> {
    [
        Overlap::Same,
        Overlap::Inside,
        Overlap::DirectlyInside,
        Overlap::Holds,
        Overlap::MayBe,
    ]
    .into_iter()
    .flat_map(|overlap| {
        let path = PathBuf::from("/work/app/target");
        let folder = PathBuf::from("/work");
        [
            Refusal::Protected {
                path: path.clone(),
                folder: folder.clone(),
                overlap,
            },
            Refusal::Kept {
                path,
                folder,
                overlap,
            },
        ]
    })
    .collect()
}

fn list_refusals_about_a_label() -> Vec<Refusal> {
    let label = || "app".to_string();
    let reason = || "a reason".to_string();
    vec![
        Refusal::EngineReplaced { label: label() },
        Refusal::NoFolder { label: label() },
        Refusal::UnshownDigest {
            label: label(),
            digest: "other@sha256:1".into(),
        },
        Refusal::EngineNotIdentified { label: label() },
        Refusal::NotAvailable {
            label: label(),
            reason: reason(),
        },
        Refusal::WrongTarget { label: label() },
        Refusal::Guard {
            label: label(),
            reason: reason(),
        },
        Refusal::OutsideSandbox {
            label: label(),
            sandbox: "/sandbox".into(),
        },
        Refusal::Running { label: label() },
        Refusal::RanSinceTheScan { label: label() },
        Refusal::LastRunUnknown { label: label() },
        Refusal::BeingRemoved { label: label() },
        Refusal::InUse { label: label() },
        Refusal::UseUnclear { label: label() },
        Refusal::EngineObjectGone { label: label() },
        Refusal::NoLongerListed { label: label() },
        Refusal::EngineObjectReplaced { label: label() },
        Refusal::UnexpectedState { label: label() },
        Refusal::CacheAgeUnknown { label: label() },
    ]
}

#[test]
fn every_refusal_names_the_item_and_says_what_to_do() {
    let mut refusals = list_refusals_about_a_path();
    refusals.extend(list_refusals_with_an_overlap());
    refusals.extend(list_refusals_about_a_label());
    let variants: HashSet<_> = refusals.iter().map(discriminant).collect();
    assert_eq!(variants.len(), VARIANTS);
    for refusal in refusals {
        let message = refusal.to_string();
        assert!(message.contains("app"), "{message}");
        let advice = name_expected_advice(&refusal);
        assert!(message.ends_with(advice), "{message}");
    }
}

#[test]
fn a_refusal_is_a_readable_sentence() {
    let refusal = Refusal::Protected {
        path: "/work/app/target".into(),
        folder: "/work".into(),
        overlap: Overlap::Inside,
    };
    assert_eq!(
        refusal.to_string(),
        "'/work/app/target' is inside '/work', which Deepwash never removes. \
         If it must go, use your file manager for it"
    );
}

#[test]
fn a_folder_that_is_protected_or_kept_itself_is_named_once() {
    let folder = || PathBuf::from("/home/zoe/Documents");
    let overlap = Overlap::Same;
    let protected = Refusal::Protected {
        path: folder(),
        folder: folder(),
        overlap,
    };
    let kept = Refusal::Kept {
        path: folder(),
        folder: folder(),
        overlap,
    };
    for (refusal, start) in [
        (
            protected,
            "this is '/home/zoe/Documents', which Deepwash never removes.",
        ),
        (
            kept,
            "this is '/home/zoe/Documents', which is in your keep list.",
        ),
    ] {
        let message = refusal.to_string();
        assert!(message.starts_with(start), "{message}");
    }
}

#[test]
fn hostile_names_are_cleaned_in_messages() {
    let refusal = Refusal::ControlCharacter {
        path: "/work/a\u{1b}[2Jb".into(),
    };
    assert!(!refusal.to_string().contains('\u{1b}'));
    let refusal = Refusal::Guard {
        label: "a\nb".into(),
        reason: "c\u{202E}d".into(),
    };
    assert!(!refusal.to_string().contains(['\n', '\u{202E}']));
}
