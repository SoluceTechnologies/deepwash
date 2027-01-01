use std::time::Duration;

use crate::metrics::network::{NetworkReader, keep_own_traffic};
use crate::metrics::{NetworkRates, Part, Rate};
use crate::platform::NetworkCounter;

const SECOND: Option<Duration> = Some(Duration::from_secs(1));

fn count(name: &str, received: u64, sent: u64) -> NetworkCounter {
    NetworkCounter {
        name: name.into(),
        received,
        sent,
        is_hardware: false,
    }
}

fn keep_names(counters: Vec<NetworkCounter>) -> Vec<String> {
    let kept = keep_own_traffic(counters).into_iter();
    kept.map(|counter| counter.name).collect()
}

#[test]
fn loopback_and_container_networks_are_left_out() {
    let names = [
        "lo",
        "lo0",
        "docker0",
        "br-0123456789ab",
        "veth12ab",
        "virbr0",
        "podman1",
        "utun3",
        "ipsec0",
        "ppp0",
        "vEthernet (Default Switch)",
        "Loopback Pseudo-Interface 1",
        "eth0",
        "en0",
        "Ethernet",
    ];
    let counters = names.map(|name| count(name, 1, 1)).to_vec();
    assert_eq!(keep_names(counters), ["eth0", "en0", "Ethernet"]);
}

#[test]
fn a_tunnel_does_not_count_its_traffic_twice() {
    let mut card = count("lan0", 1, 1);
    card.is_hardware = true;
    let tunnel = count("office", 1, 1);
    assert_eq!(keep_names(vec![tunnel, card]), ["lan0"]);
}

#[test]
fn the_rates_of_all_cards_are_added_up() {
    let mut reader = NetworkReader::default();
    let mut missing = Vec::new();
    let first = vec![count("eth0", 100, 10), count("eth1", 5, 5)];
    assert_eq!(reader.add_up(first, None, &mut missing), None);
    let second = vec![
        count("eth0", 400, 30),
        count("eth1", 15, 5),
        count("eth2", 900, 900),
    ];
    let expected = NetworkRates {
        received: Rate {
            bytes_per_second: 310,
        },
        sent: Rate {
            bytes_per_second: 20,
        },
    };
    assert_eq!(reader.add_up(second, SECOND, &mut missing), Some(expected));
    assert!(missing.is_empty());
}

#[test]
fn a_card_that_was_reset_hides_the_rate_instead_of_lowering_it() {
    let mut reader = NetworkReader::default();
    let mut missing = Vec::new();
    let first = vec![count("eth0", 100, 10), count("eth1", 500, 5)];
    reader.add_up(first, None, &mut missing);
    let second = vec![count("eth0", 400, 30), count("eth1", 3, 5)];
    assert_eq!(reader.add_up(second, SECOND, &mut missing), None);
    assert_eq!(missing[0].what, Part::Network);
}

#[test]
fn a_computer_without_a_network_card_says_so() {
    let mut missing = Vec::new();
    let only_loopback = vec![count("lo", 100, 100)];
    let rates = NetworkReader::default().add_up(only_loopback, None, &mut missing);
    assert_eq!(rates, None);
    assert_eq!(missing[0].what, Part::Network);
}
