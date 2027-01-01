mod registered;
mod shared;
mod store;

use std::path::Path;

use super::Installed;
use super::sources::gather;
use crate::safety::System;

pub(super) fn list(own_program: Option<&Path>) -> Installed {
    gather(&[&registered::list, &store::list]).finish(System::Windows, own_program)
}

#[cfg(test)]
mod tests;
