use std::fs::{self, File};

use tempfile::TempDir;

use super::samples::{self, KINDS, program};
use crate::providers::installers::signature::{InstallerKind, recognise};

pub fn recognise_bytes(name: &str, content: &[u8]) -> Option<InstallerKind> {
    let sandbox = TempDir::new().unwrap();
    let path = sandbox.path().join("file");
    fs::write(&path, content).unwrap();
    let file = File::open(&path).unwrap();
    recognise(name.as_ref(), &file, content.len() as u64)
}

#[test]
fn each_kind_is_recognised() {
    use InstallerKind::{
        AppImage, Debian, DiskImage, Iso, MacPackage, Rpm, SignedArchive, WindowsInstaller,
        WindowsPackage, WindowsProgram,
    };

    let found = KINDS.map(|(end, make)| recognise_bytes(&format!("a b.{end}"), &make()));
    let expected = [
        DiskImage,
        MacPackage,
        SignedArchive,
        WindowsInstaller,
        WindowsPackage,
        WindowsProgram,
        WindowsProgram,
        WindowsProgram,
        Debian,
        Rpm,
        AppImage,
        Iso,
    ];
    assert_eq!(found, expected.map(Some));
    let name = "Setup.EXE";
    assert_eq!(recognise_bytes(name, &samples::wix()), Some(WindowsProgram));
}

#[test]
fn each_kind_needs_its_content() {
    for (end, _) in KINDS {
        let name = format!("file.{end}");
        for (other_end, make) in KINDS {
            let both_are_xar = ["pkg", "xip"].contains(&end) && ["pkg", "xip"].contains(&other_end);
            if other_end != end && !both_are_xar {
                assert_eq!(recognise_bytes(&name, &make()), None, "{end} {other_end}");
            }
        }
        assert_eq!(recognise_bytes(&name, b"a letter"), None, "{end}");
        assert_eq!(recognise_bytes(&name, b""), None, "{end}");
    }
}

#[test]
fn each_kind_needs_its_extension() {
    for (end, make) in KINDS {
        for name in ["file", end, "file.bin", ".", &format!("{end}.part")] {
            assert_eq!(recognise_bytes(name, &make()), None, "{name}");
        }
    }
}

#[test]
fn an_ordinary_program_is_not_an_installer() {
    let words = b"made with Nullsoft, Inno Setup, rDlPtS, .wixburn and NullsoftInst";
    for content in [
        program(b".text\0\0\0", words),
        program(b".rsrc\0\0\0", words),
        program(b".rsrc\0\0\0", b""),
        samples::nullsoft_uninstaller(),
    ] {
        assert_eq!(recognise_bytes("setup.exe", &content), None);
    }
    let name = "EditorPortable.exe";
    assert_eq!(recognise_bytes(name, &samples::nullsoft()), None);
}

#[test]
fn a_truncated_or_hostile_file_is_not_one_and_does_not_panic() {
    for (end, make) in KINDS {
        let name = format!("file.{end}");
        let content = make();
        for length in (0..content.len()).step_by(1 + content.len() / 200) {
            let _ = recognise_bytes(&name, &content[..length]);
        }
        assert_eq!(recognise_bytes(&name, &content[..3]), None, "{end}");
    }
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut choose = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % below as u64).unwrap()
    };
    let sandbox = TempDir::new().unwrap();
    for round in 0..3_000 {
        let (end, make) = KINDS[round % KINDS.len()];
        let mut content = make();
        content.truncate(2_000);
        for _ in 0..=choose(8) {
            let place = choose(content.len());
            content[place] = [0, 0xff, 0x7f, choose(256) as u8][choose(4)];
        }
        let path = sandbox.path().join("file");
        fs::write(&path, &content).unwrap();
        let file = File::open(&path).unwrap();
        for end in [end, "zip", "msix", "exe"] {
            let _ = recognise(format!("a.{end}").as_ref(), &file, content.len() as u64);
        }
    }
}
