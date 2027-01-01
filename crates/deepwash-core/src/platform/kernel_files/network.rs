use crate::platform::NetworkCounter;

const SENT_AFTER_RECEIVED: usize = 7;

pub fn parse_network_counters(
    text: &str,
    is_hardware: impl Fn(&str) -> bool,
) -> Vec<NetworkCounter> {
    let parse = |line: &str| {
        let (name, counts) = line.split_once(':')?;
        let name = name.trim();
        let mut counts = counts.split_whitespace();
        Some(NetworkCounter {
            name: name.into(),
            received: counts.next()?.parse().ok()?,
            sent: counts.nth(SENT_AFTER_RECEIVED)?.parse().ok()?,
            is_hardware: is_hardware(name),
        })
    };
    text.lines().filter_map(parse).collect()
}
