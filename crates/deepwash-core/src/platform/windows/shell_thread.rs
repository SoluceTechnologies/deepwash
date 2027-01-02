use std::io;
use std::thread;

use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};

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
    act: impl FnOnce() -> io::Result<Outcome> + Send,
) -> io::Result<Outcome> {
    thread::scope(|scope| {
        let own_thread = thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn_scoped(scope, || {
                let apartment = Apartment::enter()?;
                let outcome = act();
                drop(apartment);
                outcome
            })?;
        let outcome = own_thread.join();
        outcome.unwrap_or_else(|_| Err(io::Error::other("the Windows shell could not be used")))
    })
}
