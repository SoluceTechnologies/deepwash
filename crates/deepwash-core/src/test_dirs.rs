use std::path::Path;

use crate::platform::Dirs;

pub(crate) fn make_dirs(sandbox: &Path) -> Dirs {
    Dirs {
        home: sandbox.join("home"),
        config: sandbox.join("config"),
        state: sandbox.join("state"),
        cache: sandbox.join("cache"),
    }
}
