use std::ffi::OsStr;
use std::fs::File;
use std::path::Path;

use super::archive::list_names;
use super::reading::read_at;
use super::windows_program::holds_the_mark_of_an_installer;

const MANIFEST_OF_A_PACKAGE: &str = "AppxManifest.xml";
const OF_MACOS_ONLY: &str = "__MACOSX/";
const PORTABLE: &str = "portable";
const TEXTS: [&str; 3] = ["txt", "md", "rtf"];
const TEXTS_WITHOUT_AN_END: [&str; 3] = ["license", "readme", "copying"];
const LENGTH_OF_THE_END_OF_A_DISK_IMAGE: usize = 512;
const END_OF_A_DISK_IMAGE: &[u8] = b"koly\0\0\0\x04\0\0\x02\0";
const FIRST_DESCRIPTOR_OF_AN_ISO: u64 = 32_769;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerKind {
    DiskImage,
    MacPackage,
    SignedArchive,
    WindowsInstaller,
    WindowsPackage,
    WindowsProgram,
    Debian,
    Rpm,
    AppImage,
    Iso,
    Archive,
}

impl InstallerKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::DiskImage => "disk image of macOS",
            Self::MacPackage => "package of macOS",
            Self::SignedArchive => "signed archive of macOS",
            Self::WindowsInstaller => "Windows Installer package",
            Self::WindowsPackage => "application package of Windows",
            Self::WindowsProgram => "setup program of Windows",
            Self::Debian => "Debian package",
            Self::Rpm => "RPM package",
            Self::AppImage => "AppImage",
            Self::Iso => "ISO image",
            Self::Archive => "archive that holds one installer",
        }
    }

    fn holds(self, file: &File, length: u64) -> bool {
        let starts_with = |mark: &[u8]| has_at(file, 0, mark);
        match self {
            Self::DiskImage => {
                let end = length.checked_sub(LENGTH_OF_THE_END_OF_A_DISK_IMAGE as u64);
                end.is_some_and(|end| has_at(file, end, END_OF_A_DISK_IMAGE))
            }
            Self::MacPackage | Self::SignedArchive => starts_with(b"xar!"),
            Self::WindowsInstaller => starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"),
            Self::WindowsPackage => list_names(file, length)
                .is_some_and(|names| names.iter().any(|name| name == MANIFEST_OF_A_PACKAGE)),
            Self::WindowsProgram => holds_the_mark_of_an_installer(file),
            Self::Debian => starts_with(b"!<arch>\ndebian-binary   "),
            Self::Rpm => starts_with(b"\xed\xab\xee\xdb"),
            Self::AppImage => {
                let has_its_mark = |mark| has_at(file, 8, mark);
                starts_with(b"\x7fELF") && (has_its_mark(b"AI\x01") || has_its_mark(b"AI\x02"))
            }
            Self::Iso => has_at(file, FIRST_DESCRIPTOR_OF_AN_ISO, b"CD001"),
            Self::Archive => list_names(file, length).is_some_and(|names| holds_one(&names)),
        }
    }
}

pub fn recognise(name: &OsStr, file: &File, length: u64) -> Option<InstallerKind> {
    expect(name).filter(|kind| kind.holds(file, length))
}

pub fn expect(name: &OsStr) -> Option<InstallerKind> {
    let name = name.to_string_lossy().to_lowercase();
    let end = Path::new(&name).extension()?.to_str()?;
    Some(match end {
        "dmg" => InstallerKind::DiskImage,
        "pkg" => InstallerKind::MacPackage,
        "xip" => InstallerKind::SignedArchive,
        "msi" => InstallerKind::WindowsInstaller,
        "msix" => InstallerKind::WindowsPackage,
        "exe" if !name.contains(PORTABLE) => InstallerKind::WindowsProgram,
        "deb" => InstallerKind::Debian,
        "rpm" => InstallerKind::Rpm,
        "appimage" => InstallerKind::AppImage,
        "iso" => InstallerKind::Iso,
        "zip" => InstallerKind::Archive,
        _ => return None,
    })
}

fn has_at(file: &File, position: u64, mark: &[u8]) -> bool {
    read_at(file, position, mark.len()).is_some_and(|found| found == mark)
}

fn holds_one(names: &[String]) -> bool {
    let is_a_file = |name: &&String| {
        !name.ends_with('/') && !name.starts_with(OF_MACOS_ONLY) && !is_a_text(name)
    };
    let files: Vec<&String> = names.iter().filter(is_a_file).collect();
    let [only] = files[..] else {
        return false;
    };
    let only = only.rsplit('/').next().unwrap_or(only);
    match expect(only.as_ref()) {
        Some(InstallerKind::WindowsProgram) => is_named_as_a_setup(only),
        Some(InstallerKind::Iso | InstallerKind::Archive) | None => false,
        Some(_) => true,
    }
}

fn is_named_as_a_setup(name: &str) -> bool {
    let name = name.to_lowercase();
    let says_install = name.contains("install") && !name.contains("uninstall");
    name.contains("setup") || says_install
}

fn is_a_text(name: &str) -> bool {
    let name = name.to_lowercase();
    let path = Path::new(&name);
    let (first, end) = (path.file_stem(), path.extension());
    match end {
        Some(end) => TEXTS.iter().any(|text| end == *text),
        None => first.is_some_and(|first| TEXTS_WITHOUT_AN_END.iter().any(|text| first == *text)),
    }
}
