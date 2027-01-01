#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    FreeBytesOfDisk,
    FreeShareOfDisk,
    AvailableShareOfMemory,
    UsedShareOfSwap,
    UseOfProcessor,
    DegreesAboveLimit,
    CapacityLeftInBattery,
}

struct Rule {
    measure: Measure,
    is_broken: fn(f64) -> bool,
    points: u8,
}

pub const SMALLEST_JUDGED_DISK: u64 = 10_000_000_000;
pub const SAMPLES_IN_A_ROW: usize = 3;

const RULES: [Rule; 10] = [
    cost(40, Measure::FreeBytesOfDisk, |bytes| bytes < 1e9),
    cost(25, Measure::FreeShareOfDisk, |share| share < 5.0),
    cost(10, Measure::FreeShareOfDisk, |share| share < 10.0),
    cost(25, Measure::AvailableShareOfMemory, |share| share < 5.0),
    cost(10, Measure::AvailableShareOfMemory, |share| share < 15.0),
    cost(10, Measure::UsedShareOfSwap, |share| share > 50.0),
    cost(10, Measure::UseOfProcessor, |share| share > 90.0),
    cost(25, Measure::DegreesAboveLimit, |degrees| degrees > 0.0),
    cost(10, Measure::CapacityLeftInBattery, |share| share < 60.0),
    cost(5, Measure::CapacityLeftInBattery, |share| share < 80.0),
];

const fn cost(points: u8, measure: Measure, is_broken: fn(f64) -> bool) -> Rule {
    Rule {
        measure,
        is_broken,
        points,
    }
}

pub fn find_points(measure: Measure, value: f64) -> Option<u8> {
    let rules = RULES.iter().filter(|rule| rule.measure == measure);
    let broken = rules.filter(|rule| (rule.is_broken)(value));
    broken.map(|rule| rule.points).max()
}
