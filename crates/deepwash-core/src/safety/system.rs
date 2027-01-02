use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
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

    pub(crate) fn write_path(self, path: &str) -> PathBuf {
        match self {
            Self::Windows => path.replace('/', r"\").into(),
            Self::Linux | Self::MacOs => path.into(),
        }
    }

    pub(crate) fn join(self, folder: &OsStr, below: &OsStr) -> PathBuf {
        let mut path = folder.to_owned();
        if !self.ends_with_separator(folder) {
            path.push(if self == Self::Windows { r"\" } else { "/" });
        }
        path.push(below);
        path.into()
    }

    pub(crate) fn split_names(self, path: &Path) -> Vec<String> {
        path.to_string_lossy()
            .split(|character| self.is_separator(character))
            .filter(|name| !name.is_empty() && *name != ".")
            .map(str::to_string)
            .collect()
    }

    fn is_separator(self, character: char) -> bool {
        character == '/' || (character == '\\' && self == Self::Windows)
    }

    fn ends_with_separator(self, folder: &OsStr) -> bool {
        let last_byte = folder.as_encoded_bytes().last();
        last_byte.is_some_and(|byte| self.is_separator(char::from(*byte)))
    }
}
