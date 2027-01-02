use super::parse_peak_bytes;

#[test]
fn peak_memory_is_read_from_the_process_status() {
    let status = "Name:\tdeepwash\nVmPeak:\t  900 kB\nVmHWM:\t  1234 kB\nVmRSS:\t  12 kB\n";
    assert_eq!(parse_peak_bytes(status), Some(1234 * 1024));
}

#[test]
fn status_without_peak_memory_gives_nothing() {
    assert_eq!(parse_peak_bytes("Name:\tdeepwash\nVmHWM:\tunknown\n"), None);
}
