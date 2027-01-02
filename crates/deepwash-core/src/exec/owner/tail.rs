use std::io::Read;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::scan::locking::lock;

const CHUNK_BYTES: usize = 4_096;

pub(super) struct Tail {
    kept: Arc<Mutex<Vec<u8>>>,
    is_open: Receiver<()>,
}

impl Tail {
    pub fn follow(stream: Option<impl Read + Send + 'static>, limit: usize) -> Self {
        let kept = Arc::new(Mutex::new(Vec::new()));
        let (sender, is_open) = mpsc::channel::<()>();
        let written = Arc::clone(&kept);
        thread::spawn(move || {
            let _sender = sender;
            let Some(mut stream) = stream else {
                return;
            };
            let mut chunk = [0; CHUNK_BYTES];
            while let Ok(count) = stream.read(&mut chunk) {
                if count == 0 {
                    return;
                }
                let mut kept = lock(&written);
                kept.extend_from_slice(&chunk[..count]);
                let too_many = kept.len().saturating_sub(limit);
                kept.drain(..too_many);
            }
        });
        Self { kept, is_open }
    }

    pub fn read(self, patience: Duration) -> String {
        let _ = self.is_open.recv_timeout(patience);
        String::from_utf8_lossy(&lock(&self.kept)).into_owned()
    }
}
