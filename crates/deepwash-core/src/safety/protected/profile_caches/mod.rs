mod browser;
mod linux;
mod macos;
mod windows;

#[cfg(test)]
pub(in crate::safety) use self::browser::ANY_PROFILE;
pub(crate) use self::browser::ProfileCaches;
use self::linux::LINUX;
use self::macos::MACOS;
use self::windows::WINDOWS;
use crate::safety::system::System;

pub(crate) fn list_profile_caches(system: System) -> &'static [ProfileCaches] {
    match system {
        System::Linux => LINUX,
        System::MacOs => MACOS,
        System::Windows => WINDOWS,
    }
}
