use std::io;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use windows::Win32::Foundation::{
    ERROR_CANCELLED, ERROR_ELEVATION_REQUIRED, WAIT_OBJECT_0, WIN32_ERROR,
};
use windows::Win32::System::Threading::{
    CREATE_NEW_CONSOLE, CREATE_NEW_PROCESS_GROUP, GetExitCodeProcess, GetProcessId,
    WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::platform::{borrow_handle, run_with_the_shell};

const SHOWN_AS_USUAL: i32 = 1;

pub(in crate::exec::owner) struct Started(OwnedHandle);

#[derive(Debug)]
pub(in crate::exec::owner) enum NotStarted {
    RightsRefused,
    RightsNotAsked(&'static str),
    Failed(io::Error),
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts the uninstaller that the registry names, read again and compared with what was shown"
)]
pub(in crate::exec::owner) fn start(
    file: &str,
    arguments: &str,
    folder: &Path,
    object_to_the_rights: impl FnOnce() -> Option<&'static str>,
) -> Result<Started, NotStarted> {
    let mut command = Command::new(file);
    if !arguments.is_empty() {
        command.raw_arg(arguments);
    }
    let window_of_its_own = CREATE_NEW_CONSOLE.0 | CREATE_NEW_PROCESS_GROUP.0;
    let started = command
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(window_of_its_own)
        .spawn();
    match started {
        Ok(child) => Ok(Started(child.into())),
        Err(error) if is_error(&error, ERROR_ELEVATION_REQUIRED) => {
            if let Some(why) = object_to_the_rights() {
                return Err(NotStarted::RightsNotAsked(why));
            }
            start_with_the_rights_of_the_administrator(file, arguments, folder)
        }
        Err(error) => Err(NotStarted::Failed(error)),
    }
}

fn start_with_the_rights_of_the_administrator(
    file: &str,
    arguments: &str,
    folder: &Path,
) -> Result<Started, NotStarted> {
    let (file, arguments) = (HSTRING::from(file), HSTRING::from(arguments));
    let folder = HSTRING::from(folder);
    let started = run_with_the_shell(|| ask_windows(&file, &arguments, &folder));
    started.map(Started).map_err(|error| {
        if is_error(&error, ERROR_CANCELLED) {
            NotStarted::RightsRefused
        } else {
            NotStarted::Failed(error)
        }
    })
}

#[allow(
    clippy::disallowed_methods,
    reason = "starts the same uninstaller after the question of Windows, which only this call can ask"
)]
fn ask_windows(file: &HSTRING, arguments: &HSTRING, folder: &HSTRING) -> io::Result<OwnedHandle> {
    let mut wanted = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        lpDirectory: PCWSTR(folder.as_ptr()),
        nShow: SHOWN_AS_USUAL,
        ..SHELLEXECUTEINFOW::default()
    };
    unsafe { ShellExecuteExW(&raw mut wanted) }?;
    if wanted.hProcess.is_invalid() {
        return Err(io::Error::other(
            "Windows did not tell which program it started",
        ));
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(wanted.hProcess.0) })
}

fn is_error(error: &io::Error, wanted: WIN32_ERROR) -> bool {
    let code = error.raw_os_error().map(i32::cast_unsigned);
    let wrapped = wanted.to_hresult().0.cast_unsigned();
    code.is_some_and(|code| code == wanted.0 || code == wrapped)
}

impl Started {
    pub fn identify(&self) -> u32 {
        unsafe { GetProcessId(borrow_handle(&self.0)) }
    }

    pub fn has_ended(&self) -> bool {
        unsafe { WaitForSingleObject(borrow_handle(&self.0), 0) == WAIT_OBJECT_0 }
    }

    pub fn read_code(&self) -> Option<i32> {
        let mut code = 0;
        let answer = unsafe { GetExitCodeProcess(borrow_handle(&self.0), &raw mut code) };
        answer.ok().map(|()| code.cast_signed())
    }
}
