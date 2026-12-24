use std::time::{Duration, SystemTime};

use deepwash_core::model::{Item, Size};

use super::fixtures::describe_item;
use crate::run::filters::Filters;

const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn accept(min_size: Option<u64>, older_than: Option<u32>, size: Size, days: Option<u32>) -> bool {
    let now = SystemTime::now();
    let filters = Filters {
        min_size,
        older_than,
        now,
    };
    filters.accept(&Item {
        size,
        last_used: days.map(|days| now - ONE_DAY * days),
        ..describe_item("item")
    })
}

#[test]
fn without_a_filter_everything_passes() {
    assert!(accept(None, None, Size::Unknown, None));
}

#[test]
fn a_size_passes_when_it_is_known_to_be_large_enough() {
    for (size, passes) in [
        (Size::Exact(99), false),
        (Size::Exact(100), true),
        (Size::Estimated(100), true),
        (Size::AtLeast(100), true),
        (Size::AtLeast(99), false),
        (Size::Unknown, false),
    ] {
        assert_eq!(accept(Some(100), None, size, Some(1)), passes, "{size:?}");
    }
    assert!(!accept(Some(0), None, Size::Unknown, Some(1)));
}

#[test]
fn an_age_passes_only_when_every_file_was_read() {
    assert!(accept(None, Some(5), Size::Exact(1), Some(5)));
    assert!(!accept(None, Some(5), Size::Exact(1), Some(4)));
    assert!(!accept(None, Some(5), Size::Exact(1), None));
    assert!(!accept(None, Some(5), Size::AtLeast(1), Some(50)));
    assert!(!accept(None, Some(0), Size::Unknown, Some(50)));
}

#[test]
fn a_date_to_come_is_not_an_age() {
    let now = SystemTime::now();
    let filters = Filters {
        min_size: None,
        older_than: Some(0),
        now,
    };
    let item = Item {
        last_used: Some(now + ONE_DAY),
        ..describe_item("item")
    };
    assert!(!filters.accept(&item));
}
