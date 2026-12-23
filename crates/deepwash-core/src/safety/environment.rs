use std::env;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::PathBuf;

use crate::platform::VariableLookup;

const SANDBOX_VARIABLE: &str = "DEEPWASH_SANDBOX";

pub(super) type AccountHomeLookup<'a> = &'a dyn Fn() -> io::Result<Option<PathBuf>>;

pub(super) struct Environment<'a> {
    pub sandbox: Option<&'a OsStr>,
    pub find_account_home: AccountHomeLookup<'a>,
    pub variables: VariableLookup<'a>,
}

pub(super) fn read_sandbox_variable() -> Option<OsString> {
    env::var_os(SANDBOX_VARIABLE)
}
