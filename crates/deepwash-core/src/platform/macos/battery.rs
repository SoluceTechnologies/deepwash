use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;

use crate::metrics::{Battery, Missing, Part};
use crate::platform::battery_values::describe_registry_battery;

const BATTERY_SERVICE: &CStr = c"AppleSmartBattery";
const MAIN_PORT: u32 = 0;
const NO_OPTIONS: u32 = 0;
const TEXT_IS_UTF8: u32 = 0x0800_0100;
const SIGNED_64_BITS: isize = 4;

type CoreObject = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: CoreObject);
    fn CFGetTypeID(object: CoreObject) -> usize;
    fn CFBooleanGetTypeID() -> usize;
    fn CFBooleanGetValue(boolean: CoreObject) -> u8;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberGetValue(number: CoreObject, kind: isize, value: *mut c_void) -> u8;
    fn CFStringCreateWithCString(
        allocator: CoreObject,
        text: *const c_char,
        encoding: u32,
    ) -> CoreObject;
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceGetMatchingService(port: u32, matching: *mut c_void) -> u32;
    fn IORegistryEntryCreateCFProperty(
        entry: u32,
        name: CoreObject,
        allocator: CoreObject,
        options: u32,
    ) -> CoreObject;
    fn IOObjectRelease(object: u32) -> c_int;
}

struct OwnedObject(CoreObject);

impl OwnedObject {
    fn new(object: CoreObject) -> Option<Self> {
        (!object.is_null()).then_some(Self(object))
    }
}

impl Drop for OwnedObject {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) };
    }
}

struct RegistryEntry(u32);

impl Drop for RegistryEntry {
    fn drop(&mut self) {
        unsafe { IOObjectRelease(self.0) };
    }
}

pub fn read_battery(missing: &mut Vec<Missing>) -> Option<Battery> {
    let entry = find_battery()?;
    describe_registry_battery(|name| read_number(&entry, name)).unwrap_or_else(|why| {
        missing.push(Missing::new(Part::Battery, why));
        None
    })
}

fn find_battery() -> Option<RegistryEntry> {
    let matching = unsafe { IOServiceMatching(BATTERY_SERVICE.as_ptr()) };
    if matching.is_null() {
        return None;
    }
    let entry = unsafe { IOServiceGetMatchingService(MAIN_PORT, matching) };
    (entry != 0).then_some(RegistryEntry(entry))
}

fn read_number(entry: &RegistryEntry, name: &str) -> Option<i64> {
    let name = make_text(name)?;
    let value =
        unsafe { IORegistryEntryCreateCFProperty(entry.0, name.0, ptr::null(), NO_OPTIONS) };
    to_number(&OwnedObject::new(value)?)
}

fn make_text(text: &str) -> Option<OwnedObject> {
    let text = CString::new(text).ok()?;
    OwnedObject::new(unsafe { CFStringCreateWithCString(ptr::null(), text.as_ptr(), TEXT_IS_UTF8) })
}

fn to_number(object: &OwnedObject) -> Option<i64> {
    let kind = unsafe { CFGetTypeID(object.0) };
    if kind == unsafe { CFBooleanGetTypeID() } {
        return Some(unsafe { CFBooleanGetValue(object.0) }.into());
    }
    if kind != unsafe { CFNumberGetTypeID() } {
        return None;
    }
    let mut number = 0_i64;
    let is_exact = unsafe { CFNumberGetValue(object.0, SIGNED_64_BITS, (&raw mut number).cast()) };
    (is_exact != 0).then_some(number)
}
