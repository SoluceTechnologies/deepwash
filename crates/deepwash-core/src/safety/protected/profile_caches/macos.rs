use super::browser::{ProfileCaches, chromium, safari};

pub(super) const MACOS: &[ProfileCaches] = &[
    chromium("Library/Application Support/BraveSoftware", "Brave-Browser"),
    chromium(
        "Library/Application Support/BraveSoftware",
        "Brave-Browser-Beta",
    ),
    chromium(
        "Library/Application Support/BraveSoftware",
        "Brave-Browser-Dev",
    ),
    chromium(
        "Library/Application Support/BraveSoftware",
        "Brave-Browser-Nightly",
    ),
    chromium("Library/Application Support/BraveSoftware", "Brave-Origin"),
    chromium(
        "Library/Application Support/BraveSoftware",
        "Brave-Origin-Beta",
    ),
    chromium(
        "Library/Application Support/BraveSoftware",
        "Brave-Origin-Dev",
    ),
    chromium(
        "Library/Application Support/BraveSoftware",
        "Brave-Origin-Nightly",
    ),
    chromium("Library/Application Support/Chromium", ""),
    chromium("Library/Application Support/Google/Chrome", ""),
    chromium("Library/Application Support/Google/Chrome Beta", ""),
    chromium("Library/Application Support/Google/Chrome Canary", ""),
    chromium("Library/Application Support/Google/Chrome Dev", ""),
    chromium("Library/Application Support/Microsoft Edge", ""),
    chromium("Library/Application Support/Microsoft Edge Beta", ""),
    chromium("Library/Application Support/Microsoft Edge Canary", ""),
    chromium("Library/Application Support/Microsoft Edge Dev", ""),
    chromium("Library/Application Support/Vivaldi", ""),
    chromium("Library/Application Support/Vivaldi Snapshot", ""),
    safari("Library/Containers/com.apple.Safari", "Data/Library/Caches"),
];
