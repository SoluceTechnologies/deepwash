#[cfg(any(test, windows))]
pub(in crate::exec::owner) mod codes;
#[cfg(any(test, windows))]
pub(in crate::exec::owner) mod families;
#[cfg_attr(
    not(any(test, windows)),
    allow(dead_code, reason = "only Windows registers uninstallers")
)]
pub(in crate::exec::owner) mod offer;
#[cfg(windows)]
pub(in crate::exec::owner) mod run;
#[cfg(windows)]
pub(in crate::exec::owner) mod start;
#[cfg(windows)]
mod this_computer;
#[cfg(any(test, windows))]
pub(in crate::exec::owner) mod waiting;
#[cfg_attr(
    not(any(test, windows)),
    allow(dead_code, reason = "only Windows registers uninstallers")
)]
pub(in crate::exec::owner) mod written;
