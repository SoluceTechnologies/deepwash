use super::samples::archive;
use super::signatures::recognise_bytes;
use crate::providers::installers::archive::LONGEST_DIRECTORY;
use crate::providers::installers::signature::InstallerKind;

fn is_one(names: &[&str]) -> bool {
    recognise_bytes("file.zip", &archive(names)) == Some(InstallerKind::Archive)
}

#[test]
fn an_archive_with_one_installer_and_texts_is_one() {
    for names in [
        &["Editor.dmg"][..],
        &["Editor/", "Editor/Editor 2.pkg", "Editor/README.txt"],
        &["setup.exe", "LICENSE", "Read me.RTF"],
        &["Editor.dmg", "__MACOSX/", "__MACOSX/._Editor.dmg"],
        &["EditorInstaller.exe"],
    ] {
        assert!(is_one(names), "{names:?}");
    }
}

#[test]
fn an_archive_with_anything_else_is_not_one() {
    for names in [
        &[][..],
        &["README.txt"],
        &["one.dmg", "two.dmg"],
        &["Editor.dmg", "photo.jpg"],
        &["Editor.dmg", "letter.docx"],
        &["setup.exe", "thesis.rtf"],
        &["setup.exe", "notes/diary.md"],
        &["setup.exe", "__MACOSX/thesis.docx"],
        &["Editor.dmg", ".env"],
        &["putty.exe"],
        &["uninstall.exe"],
        &["SetupPortable.exe"],
        &["disc.iso"],
        &["inner.zip"],
        &["Editor.dmg/letter"],
    ] {
        assert!(!is_one(names), "{names:?}");
    }
}

#[test]
fn a_zip_with_a_million_entries_is_given_up() {
    let name = "n".repeat(60_000);
    let folders: Vec<String> = (0..20).map(|number| format!("{name}{number}/")).collect();
    let mut names: Vec<&str> = folders.iter().map(String::as_str).collect();
    names.push("a.dmg");
    assert!(names.iter().map(|name| name.len()).sum::<usize>() > LONGEST_DIRECTORY);
    assert!(!is_one(&names));
    assert!(is_one(&names[15..]));
    let many = vec!["a/"; usize::from(u16::MAX)];
    assert!(!is_one(&many));
}

#[test]
fn a_directory_that_contradicts_itself_is_given_up() {
    let good = archive(&["a.dmg", "README.txt"]);
    assert!(recognise_bytes("file.zip", &good).is_some());
    let end = good.len() - 22;
    for (position, value) in [(4, 1), (6, 1), (8, 1), (10, 1), (12, 9), (16, 9), (20, 1)] {
        let mut file = good.clone();
        file[end + position] = value;
        assert_eq!(recognise_bytes("file.zip", &file), None, "{position}");
    }
    let mut file = good.clone();
    file.extend(b"added later");
    assert_eq!(recognise_bytes("file.zip", &file), None);
    let mut file = good.clone();
    file.splice(end..end, *b"between the directory and its end");
    assert_eq!(recognise_bytes("file.zip", &file), None);
}
