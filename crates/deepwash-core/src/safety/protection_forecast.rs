use std::path::Path;

use super::protected::ProtectedPaths;
use super::system::System;
use crate::platform::{Dirs, VariableLookup};

pub(crate) struct ProtectionForecast(ProtectedPaths);

impl ProtectionForecast {
    pub fn new(system: System, dirs: &Dirs, variables: VariableLookup) -> Self {
        let home = Some(dirs.home.as_path());
        Self(ProtectedPaths::plan(system, dirs, home, variables))
    }

    pub fn find_refusal(&self, path: &Path) -> Option<String> {
        let refusal = self.0.check_path(path).err();
        refusal.map(|refusal| refusal.to_string())
    }
}
