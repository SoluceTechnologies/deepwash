use super::Removed;
use crate::applications::{Source, is_package_name};

const NO_EPOCH: &str = "0:";

pub(in crate::exec::owner) fn read_nevra(text: &str) -> Option<Removed> {
    let (rest, architecture) = text.rsplit_once('.')?;
    let (rest, release) = rest.rsplit_once('-')?;
    let (name, version) = rest.rsplit_once('-')?;
    read_package(
        &format!("{name}.{architecture}"),
        &format!("{version}-{release}"),
    )
}

pub(in crate::exec::owner) fn read_package(name: &str, version: &str) -> Option<Removed> {
    let version = version.strip_prefix(NO_EPOCH).unwrap_or(version);
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "+-._:~^".contains(letter);
    let is_written_plainly = !version.is_empty() && version.chars().all(is_plain);
    (is_package_name(Source::Dnf, name) && is_written_plainly).then(|| Removed {
        name: name.to_string(),
        version: version.to_string(),
    })
}
