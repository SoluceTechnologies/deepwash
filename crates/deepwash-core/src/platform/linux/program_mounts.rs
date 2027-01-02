use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use super::mounts::{MOUNT_TABLE, restore_escaped_bytes};

const DEVICE_FIELD: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePlace {
    device: Vec<u8>,
    path: PathBuf,
}

impl DevicePlace {
    pub fn holds(&self, other: &Self) -> bool {
        self.device == other.device && other.path.starts_with(&self.path)
    }
}

pub struct ProgramMounts {
    own_namespace: Option<PathBuf>,
    own_table: MountTable,
    tables_of_others: HashMap<PathBuf, MountTable>,
}

impl ProgramMounts {
    pub fn read() -> Self {
        Self {
            own_namespace: read_namespace("self"),
            own_table: MountTable::read(MOUNT_TABLE),
            tables_of_others: HashMap::new(),
        }
    }

    pub fn locate(&self, path: &Path) -> Option<DevicePlace> {
        self.own_table.locate(path)
    }

    pub fn locate_for(&mut self, process_id: u32, shown_path: &Path) -> Option<DevicePlace> {
        let namespace = read_namespace(&process_id.to_string())?;
        if self.own_namespace.as_ref() == Some(&namespace) {
            return self.locate(shown_path);
        }
        let table = self.tables_of_others.entry(namespace);
        let table = table.or_insert_with(|| {
            let file = format!("/proc/{process_id}/mountinfo");
            MountTable::read(&file)
        });
        table.locate(shown_path)
    }
}

fn read_namespace(process: &str) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{process}/ns/mnt")).ok()
}

struct MountTable(Vec<MountedTree>);

struct MountedTree {
    device: Vec<u8>,
    root: PathBuf,
    mount_point: PathBuf,
}

impl MountTable {
    fn read(file: &str) -> Self {
        Self::parse(&fs::read(file).unwrap_or_default())
    }

    fn parse(text: &[u8]) -> Self {
        let lines = text.split(|byte| *byte == b'\n');
        Self(lines.filter_map(MountedTree::parse).collect())
    }

    fn locate(&self, path: &Path) -> Option<DevicePlace> {
        let around = self
            .0
            .iter()
            .filter(|tree| path.starts_with(&tree.mount_point));
        let nearest = around.max_by_key(|tree| tree.mount_point.components().count())?;
        let inside = path.strip_prefix(&nearest.mount_point).ok()?;
        Some(DevicePlace {
            device: nearest.device.clone(),
            path: nearest.root.join(inside),
        })
    }
}

impl MountedTree {
    fn parse(line: &[u8]) -> Option<Self> {
        let mut fields = line.split(|byte| *byte == b' ').skip(DEVICE_FIELD);
        let device = fields.next()?.to_vec();
        let mut read_path =
            || Some(OsString::from_vec(restore_escaped_bytes(fields.next()?)).into());
        Some(Self {
            device,
            root: read_path()?,
            mount_point: read_path()?,
        })
    }
}

#[cfg(test)]
mod tests;
