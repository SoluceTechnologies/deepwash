use super::browser::{ProfileCaches, chromium, firefox};

pub(super) const WINDOWS: &[ProfileCaches] = &[
    chromium("AppData/Local/BraveSoftware", "Brave-Browser/User Data"),
    chromium(
        "AppData/Local/BraveSoftware",
        "Brave-Browser-Beta/User Data",
    ),
    chromium("AppData/Local/BraveSoftware", "Brave-Browser-Dev/User Data"),
    chromium(
        "AppData/Local/BraveSoftware",
        "Brave-Browser-Nightly/User Data",
    ),
    chromium("AppData/Local/BraveSoftware", "Brave-Origin/User Data"),
    chromium("AppData/Local/BraveSoftware", "Brave-Origin-Beta/User Data"),
    chromium("AppData/Local/BraveSoftware", "Brave-Origin-Dev/User Data"),
    chromium(
        "AppData/Local/BraveSoftware",
        "Brave-Origin-Nightly/User Data",
    ),
    chromium("AppData/Local/Chromium/User Data", ""),
    chromium("AppData/Local/Google/Chrome Beta/User Data", ""),
    chromium("AppData/Local/Google/Chrome Dev/User Data", ""),
    chromium("AppData/Local/Google/Chrome SxS/User Data", ""),
    chromium("AppData/Local/Google/Chrome/User Data", ""),
    chromium("AppData/Local/Microsoft/Edge Beta/User Data", ""),
    chromium("AppData/Local/Microsoft/Edge Dev/User Data", ""),
    chromium("AppData/Local/Microsoft/Edge SxS/User Data", ""),
    chromium("AppData/Local/Microsoft/Edge/User Data", ""),
    firefox(
        "AppData/Local/Packages/Mozilla.Firefox_n80bbvh6b1yt2",
        "LocalCache/Local/Mozilla/Firefox/Profiles",
    ),
    chromium("AppData/Local/Vivaldi/User Data", ""),
];
