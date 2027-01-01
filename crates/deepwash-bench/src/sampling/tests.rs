use std::time::Duration;

use super::parse_processor_time;

#[test]
fn a_name_with_spaces_does_not_move_the_fields() {
    let status = "42 (a ) b) S 1 42 42 0 -1 4194304 100 0 0 0 250 50 0 0 20 0 9 0 7\n";
    let expected = Duration::from_secs(3);
    assert_eq!(parse_processor_time(status), Some(expected));
    assert_eq!(parse_processor_time("42 (a) S 1"), None);
}
