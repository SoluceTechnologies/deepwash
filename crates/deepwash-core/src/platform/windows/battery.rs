use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use crate::metrics::{Battery, Missing, Part};
use crate::platform::battery_values::describe_power_status;

pub fn read_battery(missing: &mut Vec<Missing>) -> Option<Battery> {
    let mut status = SYSTEM_POWER_STATUS::default();
    let battery = match unsafe { GetSystemPowerStatus(&raw mut status) } {
        Ok(()) => describe_power_status(
            status.BatteryFlag,
            status.BatteryLifePercent,
            status.ACLineStatus,
        ),
        Err(error) => Err(format!("The state of the battery cannot be read: {error}")),
    };
    battery.unwrap_or_else(|why| {
        missing.push(Missing::new(Part::Battery, why));
        None
    })
}
