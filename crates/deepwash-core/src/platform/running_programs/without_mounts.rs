use std::path::Path;

pub struct DevicePlace;

impl DevicePlace {
    pub fn holds(&self, _other: &Self) -> bool {
        false
    }
}

pub struct ProgramMounts;

impl ProgramMounts {
    pub fn read() -> Self {
        Self
    }

    pub fn locate(&self, _path: &Path) -> Option<DevicePlace> {
        None
    }

    pub fn locate_for(&mut self, _process_id: u32, _shown_path: &Path) -> Option<DevicePlace> {
        None
    }
}
