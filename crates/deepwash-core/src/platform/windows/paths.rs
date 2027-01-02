use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

pub fn can_be_a_socket_address(_path: &Path) -> bool {
    false
}

pub fn resolve_path(path: &Path) -> io::Result<PathBuf> {
    #[cfg(test)]
    crate::platform::questions::note_question(path);
    let real_path = simplify_verbatim_prefix(&fs::canonicalize(path)?);
    #[cfg(test)]
    crate::platform::questions::note_question(&real_path);
    Ok(real_path)
}

pub fn make_path_literal(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

pub fn normalize_for_comparison(path: &Path) -> PathBuf {
    simplify_verbatim_prefix(path)
        .to_string_lossy()
        .to_lowercase()
        .into()
}

fn simplify_verbatim_prefix(path: &Path) -> PathBuf {
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return path.to_path_buf();
    };
    let mut simplified = match prefix.kind() {
        Prefix::VerbatimDisk(letter) => OsString::from(format!("{}:", char::from(letter))),
        Prefix::VerbatimUNC(server, share) => {
            let mut network_share = OsString::from(r"\\");
            network_share.push(server);
            network_share.push(r"\");
            network_share.push(share);
            network_share
        }
        _ => return path.to_path_buf(),
    };
    simplified.push(components.as_path());
    simplified.into()
}

#[cfg(test)]
mod tests;
