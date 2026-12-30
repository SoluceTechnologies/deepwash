use deepwash_core::config::{Loaded, load};
use deepwash_core::platform::Dirs;

use crate::exit::Failure;

pub struct Session {
    pub dirs: Dirs,
    pub loaded: Loaded,
    pub warnings: Vec<String>,
}

impl Session {
    pub fn open() -> Result<Self, Failure> {
        let dirs = Dirs::from_env().map_err(Failure::usage)?;
        let loaded = load(&dirs);
        Ok(Self {
            dirs,
            loaded,
            warnings: Vec::new(),
        })
    }
}
