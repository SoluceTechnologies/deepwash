use std::ffi::OsStr;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum System {
    Linux,
    MacOs,
    Windows,
}

impl System {
    pub const CURRENT: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::MacOs
    } else {
        Self::Linux
    };

    pub fn write_path(self, path: &str) -> PathBuf {
        match self {
            Self::Windows => path.replace('/', r"\").into(),
            Self::Linux | Self::MacOs => path.into(),
        }
    }

    pub fn join(self, folder: &OsStr, below: &OsStr) -> PathBuf {
        let mut path = folder.to_owned();
        if !self.ends_with_separator(folder) {
            path.push(if self == Self::Windows { r"\" } else { "/" });
        }
        path.push(below);
        path.into()
    }

    fn ends_with_separator(self, folder: &OsStr) -> bool {
        match folder.as_encoded_bytes().last() {
            Some(b'/') => true,
            Some(b'\\') => self == Self::Windows,
            _ => false,
        }
    }
}
