use std::sync::Arc;

use deepwash_core::config::Config;
use deepwash_core::safety::Guard;

pub trait MakeGuard {
    fn make_guard(&self, config: &Config) -> Arc<dyn Guard>;
}
