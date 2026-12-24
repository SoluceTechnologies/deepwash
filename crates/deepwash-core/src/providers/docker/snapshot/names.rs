use super::facts::{ImageInfo, NetworkInfo, VolumeInfo};

const IDENTIFIER_PREFIX: &str = "sha256:";
pub const SEPARATORS: [char; 2] = ['/', '\\'];

pub fn has_image_identifier(image: &ImageInfo, written: &str) -> bool {
    remove_prefix(&image.id) == remove_prefix(written)
}

fn remove_prefix(identifier: &str) -> &str {
    identifier
        .strip_prefix(IDENTIFIER_PREFIX)
        .unwrap_or(identifier)
}

pub fn has_volume_name(volume: &VolumeInfo, written: &str) -> bool {
    volume.name == written
}

pub fn shares_its_folder(volume: &VolumeInfo, mounted: &str) -> bool {
    let is_same_name = |(one, other): (&str, &str)| one.eq_ignore_ascii_case(other);
    volume.folder.as_ref().is_some_and(|folder| {
        let mut common_length = list_parts(folder).zip(list_parts(mounted));
        common_length.all(is_same_name)
    })
}

fn list_parts(path: &str) -> impl Iterator<Item = &str> {
    let parts = path.split(SEPARATORS);
    parts.filter(|part| !part.is_empty())
}

pub fn has_network_name(network: &NetworkInfo, written: &str) -> bool {
    network.name == written || network.id.starts_with(written)
}
