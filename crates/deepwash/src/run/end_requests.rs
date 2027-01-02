#[cfg(unix)]
mod listening {
    use std::io;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use signal_hook::consts::{SIGHUP, SIGTERM};
    use signal_hook::flag;

    const CODES: [(i32, usize); 2] = [(SIGTERM, 143), (SIGHUP, 129)];

    #[derive(Default)]
    pub struct EndRequests {
        code: Arc<AtomicUsize>,
        is_over: Arc<AtomicBool>,
    }

    impl EndRequests {
        pub fn listen() -> io::Result<Self> {
            let requests = Self::default();
            for (signal, code) in CODES {
                flag::register_conditional_default(signal, Arc::clone(&requests.is_over))?;
                flag::register_usize(signal, Arc::clone(&requests.code), code)?;
            }
            Ok(requests)
        }

        pub fn find_code(&self) -> Option<i32> {
            let code = self.code.load(Ordering::SeqCst);
            i32::try_from(code).ok().filter(|code| *code != 0)
        }
    }

    impl Drop for EndRequests {
        fn drop(&mut self) {
            self.is_over.store(true, Ordering::SeqCst);
        }
    }
}

#[cfg(windows)]
mod listening {
    use std::io;

    pub struct EndRequests;

    impl EndRequests {
        #[allow(
            clippy::unnecessary_wraps,
            reason = "listening can fail on the other systems"
        )]
        pub fn listen() -> io::Result<Self> {
            Ok(Self)
        }

        #[allow(clippy::unused_self, reason = "the other systems send signals")]
        pub fn find_code(&self) -> Option<i32> {
            None
        }
    }
}

pub use listening::EndRequests;
