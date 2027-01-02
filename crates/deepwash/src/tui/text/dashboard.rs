pub const ABOUT_THE_STATE: &str = "the state of this computer";
pub const READING_THE_STATE: &str = "Reading the state of the computer";
pub const NOTHING_COSTS_POINTS: &str = "nothing costs points";
pub const NOT_CHECKED: &str = "Not checked";
pub const NOT_AVAILABLE_HERE: &str = "Not available";
pub const PARTLY_READ: &str = "Partly read";
pub const PROCESSOR: &str = "Processor";
pub const MEMORY: &str = "Memory";
pub const DISKS: &str = "Disks";
pub const NETWORK: &str = "Network";
pub const SENSORS: &str = "Sensors and battery";
pub const PROGRAMS: &str = "Programs";
pub const CONTAINER_ENGINES: &str = "Container engines";
pub const EVERYTHING: &str = "Everything that was read";
pub const TEMPERATURES_AND_FANS: &str = "Temperatures and fans";

pub fn say_score(score: u8) -> String {
    format!("{score} of 100")
}

pub fn say_read(age: &str) -> String {
    format!("read {age} ago")
}

pub fn say_started(uptime: &str) -> String {
    format!("started {uptime} ago")
}
