use super::facts::{ImageInfo, InUse, NetworkInfo, VolumeInfo};

pub struct Listed<Object> {
    pub object: Object,
    pub counted_containers: u64,
    pub other_users: InUse,
}

pub trait Usable {
    fn record_use(&mut self, in_use: InUse, used_elsewhere: InUse);
}

impl Usable for ImageInfo {
    fn record_use(&mut self, in_use: InUse, used_elsewhere: InUse) {
        (self.in_use, self.used_elsewhere) = (in_use, used_elsewhere);
    }
}

impl Usable for VolumeInfo {
    fn record_use(&mut self, in_use: InUse, used_elsewhere: InUse) {
        (self.in_use, self.used_elsewhere) = (in_use, used_elsewhere);
    }
}

impl Usable for NetworkInfo {
    fn record_use(&mut self, in_use: InUse, used_elsewhere: InUse) {
        (self.in_use, self.used_elsewhere) = (in_use, used_elsewhere);
    }
}
