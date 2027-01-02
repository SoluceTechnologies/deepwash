use std::path::Path;

use super::system::System;

const DATA_VOLUME: [&[u8]; 3] = [b"system", b"volumes", b"data"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ComparablePath {
    names: Vec<Vec<u8>>,
    shortest_length: usize,
}

impl ComparablePath {
    pub fn new(system: System, path: &Path) -> Self {
        let names = match system {
            System::Linux => split_names(path.as_os_str().as_encoded_bytes(), b'/'),
            System::MacOs => leave_data_volume(split_names(lowercase(path).as_bytes(), b'/')),
            System::Windows => split_windows_names(&lowercase(path)),
        };
        Self {
            names,
            shortest_length: usize::from(system == System::Windows),
        }
    }

    pub fn names(&self) -> &[Vec<u8>] {
        &self.names
    }

    pub fn is_filesystem_root(&self) -> bool {
        self.names.len() <= self.shortest_length
    }

    pub fn is_same_or_above(&self, other: &Self) -> bool {
        other.names.starts_with(&self.names)
    }

    pub fn is_above(&self, other: &Self) -> bool {
        self != other && self.is_same_or_above(other)
    }

    pub fn is_directly_above(&self, other: &Self) -> bool {
        self.names.len() + 1 == other.names.len() && self.is_same_or_above(other)
    }

    pub fn count_names_below(&self, other: &Self) -> Option<usize> {
        self.is_above(other)
            .then(|| other.names.len() - self.names.len())
    }

    pub fn last_names(&self, count: usize) -> &[Vec<u8>] {
        &self.names[self.names.len().saturating_sub(count)..]
    }

    pub fn network_share(&self) -> Option<&[u8]> {
        let first = self.names.first()?;
        first.starts_with(br"\\").then_some(first)
    }
}

fn lowercase(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

fn split_names(path: &[u8], separator: u8) -> Vec<Vec<u8>> {
    path.split(|byte| *byte == separator)
        .filter(|name| !name.is_empty() && *name != b".")
        .map(<[u8]>::to_vec)
        .collect()
}

fn leave_data_volume(names: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    match names.strip_prefix(&DATA_VOLUME.map(<[u8]>::to_vec)) {
        Some(names_in_data_volume) => names_in_data_volume.to_vec(),
        None => names,
    }
}

fn split_windows_names(path: &str) -> Vec<Vec<u8>> {
    let path = path.replace('/', r"\");
    let network_path = path
        .strip_prefix(r"\\?\unc\")
        .or_else(|| path.strip_prefix(r"\\").filter(|_| !is_verbatim(&path)));
    let Some(network_path) = network_path else {
        let local_path = path.strip_prefix(r"\\?\").unwrap_or(&path);
        return split_names(local_path.as_bytes(), b'\\');
    };
    let mut names = split_names(network_path.as_bytes(), b'\\');
    let below_share = names.split_off(names.len().min(2));
    let share = [br"\\".as_slice(), &names.join(&b'\\')].concat();
    [vec![share], below_share].concat()
}

fn is_verbatim(path: &str) -> bool {
    path.starts_with(r"\\?\")
}
