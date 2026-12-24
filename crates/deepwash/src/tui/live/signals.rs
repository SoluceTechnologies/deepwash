use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use super::news::News;
use crate::tui::message::Msg;

pub const CODE_AFTER_SIGTERM: i32 = 143;

pub struct Signals {
    is_asked_to_end: Arc<AtomicBool>,
}

impl Signals {
    pub fn listen(sender: &Sender<News>) -> io::Result<Self> {
        let sender = sender.clone();
        let _ = ctrlc::set_handler(move || {
            let _ = sender.send(News::Msg(Msg::Interrupt));
        });
        let is_asked_to_end = Arc::new(AtomicBool::new(false));
        listen_to_the_end(&is_asked_to_end)?;
        Ok(Self { is_asked_to_end })
    }

    pub fn is_asked_to_end(&self) -> bool {
        self.is_asked_to_end.load(Ordering::SeqCst)
    }
}

#[cfg(unix)]
fn listen_to_the_end(is_asked: &Arc<AtomicBool>) -> io::Result<()> {
    use signal_hook::consts::SIGTERM;
    use signal_hook::flag;

    flag::register_conditional_shutdown(SIGTERM, CODE_AFTER_SIGTERM, Arc::clone(is_asked))?;
    flag::register(SIGTERM, Arc::clone(is_asked))?;
    Ok(())
}

#[cfg(windows)]
#[allow(
    clippy::unnecessary_wraps,
    reason = "listening can fail on the other systems"
)]
fn listen_to_the_end(_is_asked: &Arc<AtomicBool>) -> io::Result<()> {
    Ok(())
}
