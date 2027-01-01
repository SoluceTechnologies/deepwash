use std::collections::HashMap;
use std::time::Duration;

use super::rates::Counters;
use super::snapshot::{Missing, NetworkRates, Part, Rate};
use crate::platform::{NetworkCounter, read_network_counters};

const LOOPBACK: [&str; 2] = ["lo", "lo0"];
const NETWORKS_MADE_BY_SOFTWARE: [&str; 26] = [
    "Loopback",
    "awdl",
    "bond",
    "br-",
    "bridge",
    "cali",
    "cni",
    "docker",
    "dummy",
    "flannel",
    "gif",
    "ipsec",
    "llw",
    "lxc",
    "lxd",
    "podman",
    "ppp",
    "stf",
    "tap",
    "tun",
    "utun",
    "vEthernet",
    "veth",
    "virbr",
    "vmenet",
    "vnet",
];

#[derive(Default)]
pub(super) struct NetworkReader {
    received: Counters<String>,
    sent: Counters<String>,
}

impl NetworkReader {
    pub fn read(
        &mut self,
        gap: Option<Duration>,
        missing: &mut Vec<Missing>,
    ) -> Option<NetworkRates> {
        match read_network_counters() {
            Ok(counters) => self.add_up(counters, gap, missing),
            Err(why) => {
                *self = Self::default();
                missing.push(Missing::new(Part::Network, why));
                None
            }
        }
    }

    pub fn add_up(
        &mut self,
        counters: Vec<NetworkCounter>,
        gap: Option<Duration>,
        missing: &mut Vec<Missing>,
    ) -> Option<NetworkRates> {
        let cards = keep_own_traffic(counters);
        let take = |count: fn(&NetworkCounter) -> u64| {
            let cards = cards.iter();
            cards.map(|card| (card.name.clone(), count(card))).collect()
        };
        let received = self.received.advance(take(|card| card.received), gap);
        let sent = self.sent.advance(take(|card| card.sent), gap);
        if cards.is_empty() {
            let why = "No network card was found";
            missing.push(Missing::new(Part::Network, why));
            return None;
        }
        gap?;
        let rates = add_up_rates(&received).zip(add_up_rates(&sent));
        if rates.is_none() {
            let why = "The counters of a network card started again";
            missing.push(Missing::new(Part::Network, why));
        }
        rates.map(|(received, sent)| NetworkRates { received, sent })
    }
}

pub(super) fn keep_own_traffic(mut counters: Vec<NetworkCounter>) -> Vec<NetworkCounter> {
    let has_hardware = counters.iter().any(|counter| counter.is_hardware);
    counters.retain(|counter| {
        if has_hardware {
            counter.is_hardware
        } else {
            !is_made_by_software(&counter.name)
        }
    });
    counters
}

fn is_made_by_software(name: &str) -> bool {
    let mut starts = NETWORKS_MADE_BY_SOFTWARE.iter();
    LOOPBACK.contains(&name) || starts.any(|start| name.starts_with(start))
}

fn add_up_rates(rates: &HashMap<String, Option<f64>>) -> Option<Rate> {
    if rates.is_empty() {
        return None;
    }
    let total: Option<f64> = rates.values().copied().sum();
    total.map(Rate::from_measure)
}
