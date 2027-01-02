use std::io;
use std::path::{Path, PathBuf};

use super::installed_programs::{RegistrySubkey, RegistryValue, StorePackage};
use crate::applications::RegistryView;

pub(crate) fn read_registry(
    _view: RegistryView,
    _path: &str,
    _values: &[&str],
) -> io::Result<Vec<RegistrySubkey>> {
    Err(io::ErrorKind::Unsupported.into())
}

pub(crate) fn list_registry_values(
    _view: RegistryView,
    _path: &str,
) -> io::Result<Option<Vec<RegistryValue>>> {
    Err(io::ErrorKind::Unsupported.into())
}

pub(crate) fn is_root_on_a_server(_root: &Path) -> bool {
    false
}

pub(crate) fn read_store_packages() -> io::Result<Vec<StorePackage>> {
    Err(io::ErrorKind::Unsupported.into())
}

pub(crate) fn find_windows_folder() -> Option<PathBuf> {
    None
}
