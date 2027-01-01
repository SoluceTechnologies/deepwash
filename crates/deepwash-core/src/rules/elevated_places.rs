use crate::safety::System;

pub(super) const ELEVATED_PLACES: [(System, &str); 5] = [
    (System::MacOs, "/Library/Caches"),
    (System::MacOs, "/Library/Logs"),
    (System::MacOs, "/private/var/log"),
    (System::Windows, "%SystemRoot%/Temp"),
    (
        System::Windows,
        "%SystemRoot%/SoftwareDistribution/Download",
    ),
];

pub(super) fn is_inside_an_elevated_place(system: System, path: &str) -> bool {
    list_elevated_places(system).any(|place| {
        let below = path.strip_prefix(place);
        below.is_some_and(|below| below.starts_with('/'))
    })
}

pub(super) fn describe_elevated_places(system: System) -> String {
    let places: Vec<String> = list_elevated_places(system)
        .map(|place| format!("'{place}'"))
        .collect();
    if places.is_empty() {
        return "belongs to an elevated rule, and there is no elevated rule on Linux. Remove it"
            .to_string();
    }
    let places = places.join(" or ");
    format!("belongs to an elevated rule, so it must be strictly inside {places}")
}

fn list_elevated_places(system: System) -> impl Iterator<Item = &'static str> {
    let places = ELEVATED_PLACES.into_iter();
    places.filter_map(move |(owner, place)| (owner == system).then_some(place))
}
