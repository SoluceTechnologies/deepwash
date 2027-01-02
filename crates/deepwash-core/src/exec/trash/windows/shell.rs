use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    FILEOPERATION_FLAGS, FOF_NO_CONNECTED_ELEMENTS, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
    FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation, IFileOperation,
    IFileOperationProgressSink, IShellItem, SHCreateItemFromParsingName,
};
use windows::core::HSTRING;

use super::sink::{OnlyToTheRecycleBin, Seen};
use crate::model::FileIdentity;

const THREAD_NAME: &str = "deepwash-shell";

struct Apartment;

impl Apartment {
    fn enter() -> io::Result<Self> {
        let model = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
        unsafe { CoInitializeEx(None, model) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

pub fn run_with_the_shell<Outcome: Send>(
    act: impl FnOnce() -> Outcome + Send,
) -> io::Result<Outcome> {
    thread::scope(|scope| {
        let own_thread = thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn_scoped(scope, || {
                let apartment = Apartment::enter()?;
                let outcome = act();
                drop(apartment);
                Ok(outcome)
            })?;
        let outcome = own_thread.join();
        outcome.unwrap_or_else(|_| Err(io::Error::other("the Windows shell could not be used")))
    })
}

#[allow(
    clippy::disallowed_methods,
    reason = "moves an item that the gate has cleared, and its sink stops anything but the Recycle Bin"
)]
pub fn recycle(
    shown: &str,
    path: &Path,
    identity: FileIdentity,
    seen: &Arc<Mutex<Seen>>,
) -> io::Result<()> {
    let sink: IFileOperationProgressSink = OnlyToTheRecycleBin {
        item: path.to_path_buf(),
        identity,
        seen: Arc::clone(seen),
    }
    .into();
    unsafe {
        let operation: IFileOperation =
            CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
        operation.SetOperationFlags(choose_flags())?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(shown), None)?;
        operation.DeleteItem(&item, &sink)?;
        operation.PerformOperations()?;
        if operation.GetAnyOperationsAborted()?.as_bool() {
            return Err(io::Error::other("Windows stopped before the end"));
        }
    }
    Ok(())
}

fn choose_flags() -> FILEOPERATION_FLAGS {
    FOFX_RECYCLEONDELETE
        | FOFX_EARLYFAILURE
        | FOF_NOERRORUI
        | FOF_SILENT
        | FOF_NOCONFIRMATION
        | FOF_NO_CONNECTED_ELEMENTS
}
