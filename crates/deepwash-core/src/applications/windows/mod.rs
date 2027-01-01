mod registered;
mod store;

use super::Installed;
use super::sources::gather;

pub(super) fn list() -> Installed {
    gather(&[&registered::list, &store::list])
}

#[cfg(test)]
mod tests;
