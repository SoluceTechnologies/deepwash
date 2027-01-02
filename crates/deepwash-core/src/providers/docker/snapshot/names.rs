use super::directory::Directory;
use super::facts::{NetworkInfo, VolumeInfo};
use super::listed::Listed;

const IDENTIFIER_PREFIX: &str = "sha256:";
const LENGTH_OF_A_GENERATED_NAME: usize = 64;

pub struct ImageNames<'list>(Directory<&'list str>);

impl<'list> ImageNames<'list> {
    pub fn read(identifiers: impl Iterator<Item = &'list String>) -> Self {
        let identifiers = identifiers.map(|identifier| Some(remove_prefix(identifier)));
        Self(Directory::read(identifiers))
    }

    pub fn find(&self, written: &str) -> Vec<usize> {
        self.0.find(remove_prefix(written)).collect()
    }
}

pub fn is_whole_identifier(written: &str) -> bool {
    written.starts_with(IDENTIFIER_PREFIX) || is_generated(written)
}

pub fn is_generated(name: &str) -> bool {
    let is_generated_character =
        |character: char| character.is_ascii_digit() || ('a'..='f').contains(&character);
    name.len() == LENGTH_OF_A_GENERATED_NAME && name.chars().all(is_generated_character)
}

fn remove_prefix(identifier: &str) -> &str {
    identifier
        .strip_prefix(IDENTIFIER_PREFIX)
        .unwrap_or(identifier)
}

pub fn read_volume_names(volumes: &[Listed<VolumeInfo>]) -> Directory<&str> {
    let names = volumes.iter().map(|volume| volume.object.name.as_str());
    Directory::read(names.map(Some))
}

pub struct NetworkNames<'list> {
    names: Directory<&'list str>,
    identifiers: Directory<&'list str>,
}

impl<'list> NetworkNames<'list> {
    pub fn read(networks: &'list [Listed<NetworkInfo>]) -> Self {
        let names = networks.iter().map(|network| network.object.name.as_str());
        let identifiers = networks.iter().map(|network| network.object.id.as_str());
        Self {
            names: Directory::read(names.map(Some)),
            identifiers: Directory::read(identifiers.map(Some)),
        }
    }

    pub fn find(&self, written: &str) -> Vec<usize> {
        let by_name = self.names.find(written);
        let by_identifier = self.identifiers.find_beginning_with(written);
        by_name.chain(by_identifier).collect()
    }
}
