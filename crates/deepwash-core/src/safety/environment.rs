use std::env;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use crate::platform::{VariableLookup, read_account_home};

const SANDBOX_VARIABLE: &str = "DEEPWASH_SANDBOX";

pub(super) type AccountHomeLookup<'a> = &'a dyn Fn() -> io::Result<Option<PathBuf>>;

pub(super) struct Environment<'a> {
    pub sandbox: Option<OsString>,
    pub find_account_home: AccountHomeLookup<'a>,
    pub variables: VariableLookup<'a>,
}

pub(super) fn read_system_environment() -> Environment<'static> {
    Environment {
        sandbox: env::var_os(SANDBOX_VARIABLE),
        find_account_home: &read_account_home,
        variables: &|name| env::var_os(name),
    }
}
