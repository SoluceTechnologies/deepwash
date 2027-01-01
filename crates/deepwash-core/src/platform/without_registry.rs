use std::io;

use super::installed_programs::{RegistrySubkey, StorePackage};
use crate::applications::RegistryView;

pub(crate) fn read_registry(
    _view: RegistryView,
    _path: &str,
    _values: &[&str],
) -> io::Result<Vec<RegistrySubkey>> {
    Err(io::ErrorKind::Unsupported.into())
}

pub(crate) fn read_store_packages() -> io::Result<Vec<StorePackage>> {
    Err(io::ErrorKind::Unsupported.into())
}
