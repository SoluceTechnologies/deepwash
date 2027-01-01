use std::sync::Arc;

use deepwash_core::platform::Mounts;
use deepwash_core::scan::Walker;

use crate::exit::{Exit, Failure};

pub fn start_walker(threads: Option<usize>) -> Result<Arc<Walker>, Failure> {
    let fail = |message: String| Failure::new(Exit::SomeFailed, message);
    let mounts = Mounts::load().map_err(|error| {
        fail(format!(
            "the mounted filesystems cannot be listed: {error}. Try again"
        ))
    })?;
    let walker = Walker::new(threads, Arc::new(mounts)).map_err(|error| fail(error.to_string()))?;
    Ok(Arc::new(walker))
}
