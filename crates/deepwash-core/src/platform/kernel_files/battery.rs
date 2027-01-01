use std::path::Path;

use super::files::{find_value, list_if_present, read_line};
use crate::metrics::{Battery, BatteryState, Missing, Part, Percent};
use crate::sanitize::clean_text;

const OF_A_DEVICE: &str = "Device";

struct Cell {
    capacity: Option<Percent>,
    state: Option<BatteryState>,
    now: Option<Amount>,
    full: Option<Amount>,
    first_full: Option<Amount>,
}

#[derive(Clone, Copy)]
struct Amount {
    value: u64,
    is_energy: bool,
}

pub fn read_battery(folder: &Path, missing: &mut Vec<Missing>) -> Option<Battery> {
    let supplies = list_if_present(folder).unwrap_or_else(|error| {
        let why = format!("The list of batteries cannot be read: {error}");
        missing.push(Missing::new(Part::Battery, why));
        Vec::new()
    });
    let mut cells = Vec::new();
    let mut has_unread_cell = false;
    for supply in supplies {
        if read_line(&supply.join("type")).is_none_or(|kind| kind != "Battery") {
            continue;
        }
        if read_line(&supply.join("scope")).is_some_and(|scope| scope == OF_A_DEVICE) {
            continue;
        }
        let text = read_line(&supply.join("uevent")).unwrap_or_default();
        if !belongs_to_the_computer(&text) {
            continue;
        }
        let cell = Cell::parse(&text);
        if cell.capacity.is_none() && cell.share_of_full().is_none() {
            let name = clean_text(supply.file_name().unwrap_or_default());
            let why = format!("The battery '{name}' cannot be read");
            missing.push(Missing::new(Part::Battery, why));
            has_unread_cell = true;
            continue;
        }
        cells.push(cell);
    }
    (!cells.is_empty()).then(|| describe_cells(&cells, has_unread_cell))
}

fn belongs_to_the_computer(text: &str) -> bool {
    let is = |name: &str, value: &str| find_value(text, name) == Some(value);
    !is("POWER_SUPPLY_SCOPE", OF_A_DEVICE) && !is("POWER_SUPPLY_PRESENT", "0")
}

impl Cell {
    fn parse(text: &str) -> Self {
        let find = |name: &str| find_value(text, &format!("POWER_SUPPLY_{name}"));
        let find_amount = |name: &str| {
            let read = |unit: &str| find(&format!("{unit}_{name}"))?.parse().ok();
            let amount = |is_energy| move |value| Amount { value, is_energy };
            let energy = read("ENERGY").map(amount(true));
            energy.or_else(|| read("CHARGE").map(amount(false)))
        };
        let capacity = find("CAPACITY").and_then(|capacity| capacity.parse().ok());
        Self {
            capacity: capacity.and_then(Percent::new),
            state: find("STATUS").and_then(parse_state),
            now: find_amount("NOW"),
            full: find_amount("FULL"),
            first_full: find_amount("FULL_DESIGN"),
        }
    }

    fn share_of_full(&self) -> Option<Percent> {
        add_up(
            std::slice::from_ref(self),
            |cell| cell.now,
            |cell| cell.full,
        )
    }
}

fn parse_state(status: &str) -> Option<BatteryState> {
    match status {
        "Charging" => Some(BatteryState::Charging),
        "Discharging" => Some(BatteryState::Discharging),
        "Full" => Some(BatteryState::Full),
        "Not charging" => Some(BatteryState::NotCharging),
        _ => None,
    }
}

fn describe_cells(cells: &[Cell], has_unread_cell: bool) -> Battery {
    let charge = add_up(cells, |cell| cell.now, |cell| cell.full);
    Battery {
        charge: charge.or_else(|| average_capacity(cells)),
        state: choose_state(cells),
        capacity_left: add_up(cells, |cell| cell.full, |cell| cell.first_full),
        has_unread_cell,
    }
}

fn add_up(
    cells: &[Cell],
    part: fn(&Cell) -> Option<Amount>,
    whole: fn(&Cell) -> Option<Amount>,
) -> Option<Percent> {
    let is_energy = part(cells.first()?)?.is_energy;
    let add_up = |find: fn(&Cell) -> Option<Amount>| {
        let mut cells = cells.iter();
        cells.try_fold(0_u64, |total, cell| {
            let amount = find(cell).filter(|amount| amount.is_energy == is_energy)?;
            total.checked_add(amount.value)
        })
    };
    Percent::of(add_up(part)?, add_up(whole)?)
}

fn average_capacity(cells: &[Cell]) -> Option<Percent> {
    let capacities = cells.iter().map(|cell| cell.capacity.map(Percent::value));
    let total: f64 = capacities.sum::<Option<f64>>()?;
    Percent::new(total / cells.len() as f64)
}

fn choose_state(cells: &[Cell]) -> Option<BatteryState> {
    let states = [
        BatteryState::Discharging,
        BatteryState::Charging,
        BatteryState::NotCharging,
        BatteryState::Full,
    ];
    let is_in_a_cell = |state: &BatteryState| cells.iter().any(|cell| cell.state == Some(*state));
    states.into_iter().find(is_in_a_cell)
}
