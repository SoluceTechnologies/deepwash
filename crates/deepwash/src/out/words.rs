use std::time::{Duration, SystemTime};

use deepwash_core::metrics::{Part, Rate};
use deepwash_core::model::{Size, Tool};
use deepwash_core::rules::Family;
use deepwash_core::safety::System;
use deepwash_core::units::{format_size, group_digits};

pub const AT_LEAST: &str = "≥";
const OBSERVED: &str = "observed: ";
const SECONDS_IN_A_DAY: u64 = 24 * 60 * 60;
const DAYS_IN_TEN_YEARS: u64 = 3_650;

pub fn name_tool(tool: Tool) -> &'static str {
    match tool {
        Tool::Clean => "Clean",
        Tool::Docker => "Docker",
        Tool::Purge => "Purge",
        Tool::Installer => "Installer",
        Tool::Analyze => "Analyze",
        Tool::Uninstall => "Uninstall",
        Tool::Optimize => "Optimize",
    }
}

pub fn describe_tool(tool: Tool) -> &'static str {
    match tool {
        Tool::Clean => "caches of your applications and developer tools",
        Tool::Docker => "containers, images and caches",
        Tool::Purge => "build output of your projects",
        Tool::Installer => "old installers you downloaded",
        Tool::Analyze => "where the space of a folder goes",
        Tool::Uninstall => "applications and what they leave behind",
        Tool::Optimize => "what this computer needs",
    }
}

pub fn name_part(part: Part) -> &'static str {
    match part {
        Part::Rates => "rates",
        Part::Uptime => "time since the start",
        Part::Processor => "processor use",
        Part::ProcessorName => "name of the processor",
        Part::Load => "load average",
        Part::Memory => "memory",
        Part::Swap => "swap use",
        Part::Disks => "disks",
        Part::DiskActivity => "disk activity",
        Part::Network => "network",
        Part::Graphics => "graphics",
        Part::Temperatures => "temperatures",
        Part::Fans => "fans",
        Part::Battery => "battery",
        Part::Programs => "programs",
    }
}

pub fn list_parts(parts: &[Part]) -> String {
    let names: Vec<&str> = parts.iter().copied().map(name_part).collect();
    names.join(", ")
}

pub fn say_rate(rate: Rate) -> String {
    format!("{}/s", format_size(Size::Exact(rate.bytes_per_second)))
}

pub fn say_uptime(uptime: Duration) -> String {
    let minutes = uptime.as_secs() / 60;
    let (days, hours, minutes) = (minutes / 1_440, minutes / 60 % 24, minutes % 60);
    match (days, hours) {
        (0, 0) => format!("{minutes} min"),
        (0, _) => format!("{hours} h {minutes} min"),
        (1, _) => format!("1 day {hours} h"),
        _ => format!("{days} days {hours} h"),
    }
}

pub const SYSTEMS: [System; 3] = [System::Linux, System::MacOs, System::Windows];

pub fn name_system(system: System) -> &'static str {
    match system {
        System::Linux => "Linux",
        System::MacOs => "macOS",
        System::Windows => "Windows",
    }
}

pub fn name_family(family: Family) -> &'static str {
    match family {
        Family::System => "System",
        Family::Apps => "Applications",
        Family::Browsers => "Browsers",
        Family::Dev => "Developer tools",
        Family::Ai => "AI tools",
        Family::Games => "Games",
        Family::Comms => "Communication",
        Family::Media => "Media",
        Family::Leftovers => "Leftovers of removed applications",
        Family::Trash => "Trash",
    }
}

pub fn name_source_of_applications(source: &str) -> &str {
    match source {
        "bundle" => "Applications folder",
        "cask" => "Homebrew",
        "flatpak" => "Flatpak",
        "flatpak-user" => "Flatpak, your account",
        "registered" => "Windows",
        "snap" => "Snap",
        "store" => "Microsoft Store",
        "appimage" => "AppImage",
        other => other,
    }
}

pub fn say_source(source: &str) -> String {
    match source.strip_prefix(OBSERVED) {
        Some(program) => format!("observed with {program}"),
        None => source.to_string(),
    }
}

pub fn say_size(size: Size) -> String {
    let known = format_size(Size::Exact(size.known_bytes()));
    match size {
        Size::Unknown | Size::AtLeast(0) => "unknown size".into(),
        Size::Exact(_) => known,
        Size::AtLeast(_) => format!("at least {known}"),
        Size::Estimated(_) => format!("estimated {known}"),
    }
}

pub fn write_size(size: Size, at_least: &str) -> String {
    match size {
        Size::Unknown | Size::AtLeast(0) => say_size(size),
        _ => replace_signs(&format_size(size), at_least),
    }
}

pub fn replace_signs(text: &str, at_least: &str) -> String {
    text.replace(AT_LEAST, at_least)
}

pub fn say_count(count: usize, name: &str) -> String {
    if count == 1 {
        format!("1 {name}")
    } else {
        format!("{count} {name}s")
    }
}

pub fn write_count(count: u64, name: &str) -> String {
    let end = if count == 1 { "" } else { "s" };
    format!("{} {name}{end}", group_digits(count))
}

pub fn find_share(part: Size, whole: Size) -> Option<f64> {
    let (part, whole) = (
        part.tells_something().then(|| part.known_bytes())?,
        whole.known_bytes(),
    );
    Some((part as f64 / whole.max(1) as f64).min(1.0))
}

pub fn say_share(part: Size, whole: Size) -> String {
    match find_share(part, whole).map(|share| share * 100.0) {
        None => String::new(),
        Some(percentage) if percentage > 0.0 && percentage < 1.0 => "<1 %".into(),
        Some(percentage) => format!("{percentage:.0} %"),
    }
}

pub fn say_age(changed: Option<SystemTime>, now: SystemTime) -> String {
    let age = changed.and_then(|changed| now.duration_since(changed).ok());
    match age.map(|age| age.as_secs() / SECONDS_IN_A_DAY) {
        None => "unknown age".into(),
        Some(0) => "today".into(),
        Some(1) => "1 day ago".into(),
        Some(days) if days > DAYS_IN_TEN_YEARS => "10+ years ago".into(),
        Some(days) => format!("{days} days ago"),
    }
}

pub fn find_width(texts: impl Iterator<Item = String>) -> usize {
    texts.map(|text| text.chars().count()).max().unwrap_or(0)
}

#[cfg(test)]
mod tests;
