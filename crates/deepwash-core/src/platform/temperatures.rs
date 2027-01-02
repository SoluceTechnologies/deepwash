use std::ops::RangeInclusive;

const PLAUSIBLE: RangeInclusive<f64> = -60.0..=200.0;

pub fn keep_plausible(celsius: f64) -> Option<f64> {
    PLAUSIBLE.contains(&celsius).then_some(celsius)
}

pub fn keep_plausible_critical(celsius: f64) -> Option<f64> {
    keep_plausible(celsius).filter(|celsius| *celsius > 0.0)
}
