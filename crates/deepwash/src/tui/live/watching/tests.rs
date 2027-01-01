use std::sync::mpsc;
use std::time::Duration;

use super::Watching;
use crate::tui::live::news::News;
use crate::tui::message::Message;

const ONE_HOUR: Duration = Duration::from_secs(3_600);
const PATIENCE: Duration = Duration::from_secs(30);

#[test]
fn a_page_that_is_left_stops_the_samples_at_once() {
    let (sender, news) = mpsc::channel();
    let mut watching = Watching::new(ONE_HOUR, sender);
    watching.start().unwrap();
    let first = news.recv_timeout(PATIENCE).unwrap();
    assert!(matches!(first, News::Message(Message::Sampled(_))));
    watching.stop();
    drop(watching);
    let after = news.recv_timeout(PATIENCE);
    assert!(matches!(after, Err(mpsc::RecvTimeoutError::Disconnected)));
}
