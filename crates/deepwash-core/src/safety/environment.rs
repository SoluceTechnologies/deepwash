use std::env;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use super::unasked_mount::ServedMountsReader;
use crate::platform::{Mounts, VariableLookup, read_account_home, read_served_mounts};

pub(super) const SANDBOX_VARIABLE: &str = "DEEPWASH_SANDBOX";

pub(super) type MountsLoader = Box<dyn Fn() -> io::Result<Arc<Mounts>> + Send + Sync>;
pub(super) type AccountHomeLookup<'a> = &'a dyn Fn() -> io::Result<Option<PathBuf>>;

pub(super) struct Environment<'a> {
    pub sandbox: Option<OsString>,
    pub find_account_home: AccountHomeLookup<'a>,
    pub variables: VariableLookup<'a>,
    pub load_mounts: MountsLoader,
    pub read_served_mounts: ServedMountsReader,
}

pub(super) fn read_system_environment() -> Environment<'static> {
    Environment {
        sandbox: env::var_os(SANDBOX_VARIABLE),
        find_account_home: &read_account_home,
        variables: &|name| env::var_os(name),
        load_mounts: Box::new(|| Mounts::load().map(Arc::new)),
        read_served_mounts: Arc::new(read_served_mounts),
    }
}
