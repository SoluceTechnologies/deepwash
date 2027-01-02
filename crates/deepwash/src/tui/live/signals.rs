use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;

use super::news::News;
use crate::tui::message::Message;

pub const CODE_AFTER_A_CLOSED_TERMINAL: i32 = 129;

pub struct Signals {
    code: Arc<AtomicUsize>,
    interrupts: Arc<AtomicUsize>,
}

impl Signals {
    pub fn listen(sender: &Sender<News>) -> io::Result<Self> {
        let sender = sender.clone();
        let interrupts = Arc::<AtomicUsize>::default();
        let counted = Arc::clone(&interrupts);
        let _ = ctrlc::set_handler(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            let _ = sender.send(News::Message(Message::Interrupt));
        });
        let code = Arc::default();
        listen_to_the_end(&code)?;
        Ok(Self { code, interrupts })
    }

    pub fn count_interrupts(&self) -> usize {
        self.interrupts.load(Ordering::SeqCst)
    }

    pub fn find_code_of_the_end(&self) -> Option<i32> {
        let code = self.code.load(Ordering::SeqCst);
        i32::try_from(code).ok().filter(|code| *code != 0)
    }
}

#[cfg(unix)]
fn listen_to_the_end(code: &Arc<AtomicUsize>) -> io::Result<()> {
    use std::sync::atomic::AtomicBool;

    use signal_hook::consts::{SIGHUP, SIGTERM};
    use signal_hook::flag;

    for (signal, code_after_it) in [(SIGTERM, 143), (SIGHUP, 129)] {
        let has_come = Arc::new(AtomicBool::new(false));
        flag::register_conditional_shutdown(signal, code_after_it, Arc::clone(&has_come))?;
        flag::register(signal, has_come)?;
        let code_after_it = usize::try_from(code_after_it).unwrap_or_default();
        flag::register_usize(signal, Arc::clone(code), code_after_it)?;
    }
    Ok(())
}

#[cfg(windows)]
#[allow(
    clippy::unnecessary_wraps,
    reason = "listening can fail on the other systems"
)]
fn listen_to_the_end(_code: &Arc<AtomicUsize>) -> io::Result<()> {
    Ok(())
}
