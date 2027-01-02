use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::Watching;
use crate::commands::Sample;
use crate::tui::live::news::News;
use crate::tui::message::Message;

const ONE_HOUR: Duration = Duration::from_secs(3_600);
const PATIENCE: Duration = Duration::from_secs(30);

fn take_sample(news: &mpsc::Receiver<News>) -> Sample {
    match news.recv_timeout(PATIENCE).unwrap() {
        News::Message(Message::Sampled(sample)) => sample,
        _ => panic!("a sample was expected"),
    }
}

#[test]
fn a_page_that_is_left_stops_the_samples_at_once() {
    let (sender, news) = mpsc::channel();
    let mut watching = Watching::new(ONE_HOUR, sender.clone());
    drop(sender);
    watching.start().unwrap();
    take_sample(&news);
    watching.stop();
    watching.sender = mpsc::channel().0;
    let end = Instant::now() + PATIENCE;
    while let Ok(late) = news.recv_timeout(end.saturating_duration_since(Instant::now())) {
        assert!(matches!(late, News::Message(Message::Sampled(_))));
    }
    assert!(Instant::now() < end, "the thread still holds its sender");
}

#[test]
fn the_first_rates_come_soon_also_with_a_long_interval() {
    let (sender, news) = mpsc::channel();
    let mut watching = Watching::new(ONE_HOUR, sender);
    watching.start().unwrap();
    assert_eq!(take_sample(&news).snapshot.processor.total, None);
    assert!(take_sample(&news).snapshot.processor.total.is_some());
}
