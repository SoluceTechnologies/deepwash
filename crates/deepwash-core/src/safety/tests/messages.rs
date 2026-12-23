use std::io;
use std::path::PathBuf;

use crate::model::Tool;
use crate::safety::Refusal;
use crate::safety::forbidden_folder::Overlap;

#[test]
fn a_refusal_says_what_why_and_what_to_do() {
    let path = || PathBuf::from("/work/app/target");
    for (refusal, expected) in [
        (
            Refusal::Protected {
                path: path(),
                folder: "/work".into(),
                overlap: Overlap::Inside,
            },
            "'/work/app/target' is inside '/work', which Deepwash never removes",
        ),
        (
            Refusal::Kept {
                path: path(),
                folder: "/work/app/target/data".into(),
                overlap: Overlap::Holds,
            },
            "'/work/app/target' contains '/work/app/target/data', which is in your keep list. \
             Remove it from 'keep' in the config file if it may go",
        ),
        (
            Refusal::UnresolvedParent {
                path: path(),
                source: io::Error::other("denied"),
            },
            "the folder holding '/work/app/target' cannot be reached: denied. \
             Check that it still exists and that you can open it",
        ),
        (
            Refusal::Replaced { path: path() },
            "'/work/app/target' is no longer what the scan found. Scan again to see its new content",
        ),
        (
            Refusal::NoGuard {
                path: path(),
                tool: Tool::Purge,
            },
            "'/work/app/target' was left alone, because no check is registered for Purge. \
             This is a defect in Deepwash, please report it",
        ),
    ] {
        assert_eq!(refusal.to_string(), expected);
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
