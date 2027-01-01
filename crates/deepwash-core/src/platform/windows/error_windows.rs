use windows::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SetThreadErrorMode, THREAD_ERROR_MODE,
};

pub struct ErrorWindowsClosed {
    previous: Option<THREAD_ERROR_MODE>,
}

impl ErrorWindowsClosed {
    pub fn start() -> Self {
        let mut previous = THREAD_ERROR_MODE::default();
        let outcome =
            unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, Some(&raw mut previous)) };
        Self {
            previous: outcome.is_ok().then_some(previous),
        }
    }
}

impl Drop for ErrorWindowsClosed {
    fn drop(&mut self) {
        if let Some(previous) = self.previous {
            let _ = unsafe { SetThreadErrorMode(previous, None) };
        }
    }
}
