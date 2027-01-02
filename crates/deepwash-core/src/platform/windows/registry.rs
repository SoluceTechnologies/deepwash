use std::io;

use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_UNSUPPORTED_TYPE, WIN32_ERROR,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    REG_DWORD, REG_SAM_FLAGS, REG_VALUE_TYPE, RRF_NOEXPAND, RRF_RT_REG_DWORD, RRF_RT_REG_EXPAND_SZ,
    RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegGetValueW, RegOpenKeyExW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use crate::applications::RegistryView;
use crate::platform::installed_programs::{RegistrySubkey, RegistryValue};

const LONGEST_KEY_NAME: usize = 256;
const LONGEST_VALUE_NAME: usize = 16_384;
const LONGEST_VALUE: usize = 65_536;

pub(crate) fn read_registry(
    view: RegistryView,
    path: &str,
    values: &[&str],
) -> io::Result<Vec<RegistrySubkey>> {
    let (root, access) = choose_root(view);
    let key = match OpenKey::open(root, path, access) {
        Ok(key) => key,
        Err(ERROR_FILE_NOT_FOUND) => return Ok(Vec::new()),
        Err(error) => return Err(explain(error)),
    };
    let names = key.list_subkeys()?.into_iter();
    Ok(names
        .map(|name| key.read_subkey(name, access, values))
        .collect())
}

pub(crate) fn list_registry_values(
    view: RegistryView,
    path: &str,
) -> io::Result<Option<Vec<RegistryValue>>> {
    let (root, access) = choose_root(view);
    match OpenKey::open(root, path, access) {
        Ok(key) => key.list_values().map(Some),
        Err(ERROR_FILE_NOT_FOUND) => Ok(None),
        Err(error) => Err(explain(error)),
    }
}

fn choose_root(view: RegistryView) -> (HKEY, REG_SAM_FLAGS) {
    match view {
        RegistryView::Machine64 => (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY),
        RegistryView::Machine32 => (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_32KEY),
        RegistryView::User => (HKEY_CURRENT_USER, KEY_READ),
    }
}

struct OpenKey(HKEY);

impl Drop for OpenKey {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

impl OpenKey {
    fn open(parent: HKEY, path: &str, access: REG_SAM_FLAGS) -> Result<Self, WIN32_ERROR> {
        let mut key = HKEY::default();
        let path = HSTRING::from(path);
        let outcome = unsafe { RegOpenKeyExW(parent, &path, None, access, &raw mut key) };
        if outcome.is_err() {
            return Err(outcome);
        }
        Ok(Self(key))
    }

    fn list_subkeys(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for position in 0.. {
            let mut name = [0; LONGEST_KEY_NAME];
            let mut length = name.len() as u32;
            let outcome = unsafe {
                RegEnumKeyExW(
                    self.0,
                    position,
                    Some(PWSTR(name.as_mut_ptr())),
                    &raw mut length,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if outcome == ERROR_NO_MORE_ITEMS {
                break;
            }
            if outcome.is_err() {
                return Err(explain(outcome));
            }
            let name = String::from_utf16(&name[..length as usize]);
            names.push(name.map_err(io::Error::other)?);
        }
        Ok(names)
    }

    fn list_values(&self) -> io::Result<Vec<RegistryValue>> {
        let mut values = Vec::new();
        for position in 0.. {
            let mut name = vec![0; LONGEST_VALUE_NAME];
            let mut length = name.len() as u32;
            let outcome = unsafe {
                RegEnumValueW(
                    self.0,
                    position,
                    Some(PWSTR(name.as_mut_ptr())),
                    &raw mut length,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if outcome == ERROR_NO_MORE_ITEMS {
                break;
            }
            if outcome.is_err() {
                return Err(explain(outcome));
            }
            let name = String::from_utf16(&name[..length as usize]);
            let name = name.map_err(io::Error::other)?;
            let mut read = RegistrySubkey::default();
            self.add_value(&name, &mut read)?;
            let text = read.texts.pop().map(|(_, text)| text);
            values.push(RegistryValue { name, text });
        }
        Ok(values)
    }

    fn read_subkey(&self, name: String, access: REG_SAM_FLAGS, values: &[&str]) -> RegistrySubkey {
        let mut subkey = RegistrySubkey {
            name,
            ..RegistrySubkey::default()
        };
        let outcome = Self::open(self.0, &subkey.name, access)
            .map_err(explain)
            .and_then(|key| {
                values
                    .iter()
                    .try_for_each(|name| key.add_value(name, &mut subkey))
            });
        subkey.problem = outcome.err().map(|error| error.to_string());
        subkey
    }

    fn add_value(&self, value: &str, subkey: &mut RegistrySubkey) -> io::Result<()> {
        let name = HSTRING::from(value);
        let mut content = vec![0_u16; LONGEST_VALUE];
        let mut length = (content.len() * size_of::<u16>()) as u32;
        let mut kind = REG_VALUE_TYPE::default();
        let accepted = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_RT_REG_DWORD | RRF_NOEXPAND;
        let outcome = unsafe {
            RegGetValueW(
                self.0,
                PCWSTR::null(),
                &name,
                accepted,
                Some(&raw mut kind),
                Some(content.as_mut_ptr().cast()),
                Some(&raw mut length),
            )
        };
        if outcome == ERROR_FILE_NOT_FOUND || outcome == ERROR_UNSUPPORTED_TYPE {
            return Ok(());
        }
        if outcome.is_err() {
            return Err(explain(outcome));
        }
        if kind == REG_DWORD {
            let number = u32::from(content[0]) | u32::from(content[1]) << 16;
            subkey.numbers.push((value.to_string(), number));
        } else {
            let text = content.split(|unit| *unit == 0).next().unwrap_or_default();
            let text = String::from_utf16_lossy(text);
            subkey.texts.push((value.to_string(), text));
        }
        Ok(())
    }
}

fn explain(error: WIN32_ERROR) -> io::Error {
    io::Error::from_raw_os_error(error.0.cast_signed())
}

#[cfg(test)]
mod tests;
