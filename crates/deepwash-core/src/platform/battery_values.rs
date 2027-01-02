use crate::metrics::{Battery, BatteryState, Percent};

#[cfg(any(target_os = "macos", test))]
pub fn describe_registry_battery(
    find: impl Fn(&str) -> Option<i64>,
) -> Result<Option<Battery>, String> {
    const LARGEST_PERCENTAGE: u64 = 100;
    let count = |name: &str| find(name).and_then(|value| u64::try_from(value).ok());
    let is_set = |name: &str| find(name).map(|value| value != 0);
    if is_set("BatteryInstalled") == Some(false) {
        return Ok(None);
    }
    let fullest = count("MaxCapacity");
    let share = count("CurrentCapacity").zip(fullest);
    let charge = share.and_then(|(now, full)| Percent::of(now, full));
    if charge.is_none() {
        return Err("The battery does not tell its charge".into());
    }
    let raw = count("AppleRawMaxCapacity");
    let raw = raw.or_else(|| fullest.filter(|full| *full > LARGEST_PERCENTAGE));
    let worn = raw.zip(count("DesignCapacity"));
    let is_plugged_in = is_set("ExternalConnected");
    let state = if is_set("FullyCharged") == Some(true) && is_plugged_in != Some(false) {
        Some(BatteryState::Full)
    } else if is_set("IsCharging") == Some(true) {
        Some(BatteryState::Charging)
    } else {
        is_plugged_in.map(choose_idle_state)
    };
    Ok(Some(Battery {
        charge,
        state,
        capacity_left: worn.and_then(|(full, first)| Percent::of(full, first)),
        has_unread_cell: false,
    }))
}

#[cfg(any(windows, test))]
pub fn describe_power_status(
    flags: u8,
    percentage: u8,
    power_line: u8,
) -> Result<Option<Battery>, String> {
    const UNKNOWN: u8 = 255;
    const WITHOUT_BATTERY: u8 = 128;
    const CHARGING: u8 = 8;
    const LARGEST_PERCENTAGE: u8 = 100;
    if flags == UNKNOWN {
        return Err("Windows does not tell whether there is a battery".into());
    }
    if flags & WITHOUT_BATTERY != 0 {
        return Ok(None);
    }
    if percentage > LARGEST_PERCENTAGE {
        return Err("The battery does not tell its charge".into());
    }
    let state = match power_line {
        _ if flags & CHARGING != 0 => Some(BatteryState::Charging),
        0 => Some(choose_idle_state(false)),
        1 if percentage == LARGEST_PERCENTAGE => Some(BatteryState::Full),
        1 => Some(choose_idle_state(true)),
        _ => None,
    };
    Ok(Some(Battery {
        charge: Percent::new(percentage.into()),
        state,
        capacity_left: None,
        has_unread_cell: false,
    }))
}

fn choose_idle_state(is_plugged_in: bool) -> BatteryState {
    if is_plugged_in {
        BatteryState::NotCharging
    } else {
        BatteryState::Discharging
    }
}

#[cfg(test)]
mod tests;
