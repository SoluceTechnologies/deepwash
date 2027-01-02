mod registered;
mod shared;
mod store;

#[cfg(windows)]
pub(crate) use registered::{find_registered, is_registered};

use std::path::Path;

use super::Installed;
use super::sources::gather;
use super::times::Times;
use crate::safety::System;

pub(super) fn list(own_program: Option<&Path>, times: &Times) -> Installed {
    gather(
        &[("registry", &registered::list), ("store", &store::list)],
        times,
    )
    .finish(System::Windows, own_program)
}

#[cfg(test)]
mod tests;
