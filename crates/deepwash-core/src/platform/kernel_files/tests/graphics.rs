use std::time::Instant;

use tempfile::tempdir;

use super::write_files;
use crate::metrics::{Graphics, Missing, Part, Percent};
use crate::platform::kernel_files::graphics::GraphicsReader;

fn read(files: &[(&str, &str)]) -> (Vec<Graphics>, Vec<Missing>) {
    let folder = tempdir().unwrap();
    write_files(folder.path(), files);
    let mut missing = Vec::new();
    let cards = GraphicsReader::default().read(folder.path(), Instant::now(), &mut missing);
    (cards, missing)
}

#[test]
fn a_card_tells_how_busy_it_is_and_its_memory() {
    let (cards, missing) = read(&[
        ("card0/device/uevent", "DRIVER=madeup\nPCI_ID=0:0\n"),
        ("card0/device/gpu_busy_percent", "37\n"),
        ("card0/device/mem_info_vram_total", "4000\n"),
        ("card0/device/mem_info_vram_used", "1000\n"),
        ("card0-HDMI-A-1/status", "connected\n"),
        ("renderD128/device/uevent", "DRIVER=madeup\n"),
    ]);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].name, "madeup");
    assert_eq!(cards[0].busy.map(Percent::value), Some(37.0));
    assert_eq!(cards[0].memory_total, Some(4_000));
    assert_eq!(cards[0].memory_used, Some(1_000));
    assert!(missing.is_empty());
}

#[test]
fn a_driver_that_writes_nothing_is_named_with_the_reason() {
    let (cards, missing) = read(&[("card0/device/uevent", "DRIVER=silent\n")]);
    assert_eq!(cards[0].busy, None);
    assert_eq!(cards[0].memory_total, None);
    assert_eq!(missing[0].what, Part::Graphics);
    assert!(missing[0].why.contains("silent"));
}

#[test]
fn a_sleeping_card_is_not_woken() {
    let (cards, missing) = read(&[
        ("card0/device/uevent", "DRIVER=madeup\n"),
        ("card0/device/power/runtime_status", "suspended\n"),
        ("card0/device/gpu_busy_percent", "99\n"),
    ]);
    assert_eq!(cards[0].busy, None);
    assert!(missing[0].why.contains("asleep"));
}

#[test]
fn a_computer_without_a_card_has_an_empty_list() {
    let (cards, missing) = read(&[("version", "drm 1.1.0\n")]);
    assert!(cards.is_empty());
    assert!(missing.is_empty());
}
