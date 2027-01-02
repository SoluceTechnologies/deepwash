use super::{SYSTEMS, accept_path, refuse_path};

#[test]
fn a_wildcard_never_comes_before_the_first_name() {
    for path in ["~/*", "~/*/cache", "~/*/*/cache"] {
        for system in SYSTEMS {
            refuse_path(system, path, "before the first name");
        }
    }
    for path in ["%LOCALAPPDATA%/*", "%APPDATA%/*/Cache"] {
        refuse_path("windows", path, "before the first name");
    }
}

#[test]
fn a_path_has_two_components_below_home_at_least() {
    for (system, path) in [
        ("linux", "~/.cache"),
        ("linux", "~/.npm"),
        ("linux", "~/snap"),
        ("macos", "~/Library"),
        ("windows", "~/AppData"),
    ] {
        refuse_path(system, path, "two at least below '~/'");
    }
    accept_path("linux", "~/.npm/_cacache");
}

#[test]
fn a_path_below_home_starts_with_a_folder_that_is_not_of_the_person() {
    for system in SYSTEMS {
        for path in [
            "~/Projects/*",
            "~/Documents/*",
            "~/Downloads/*",
            "~/Desktop/tool",
            "~/bin/tool",
            "~/library/Caches/tool",
            "~/Application Data/tool",
            "~/Local Settings/tool",
        ] {
            refuse_path(system, path, "may belong to the person");
        }
    }
    for (path, own_system) in [
        ("~/Library/Caches/tool", "macos"),
        ("~/AppData/LocalLow/tool", "windows"),
    ] {
        accept_path(own_system, path);
        for system in SYSTEMS.into_iter().filter(|system| *system != own_system) {
            refuse_path(system, path, "may belong to the person");
        }
    }
    for path in ["~/.tool/cache", "~/go/pkg/mod", "~/snap/tool/common/.cache"] {
        accept_path("linux", path);
    }
}

fn refuse_shared_folder(system: &str, folder: &str) {
    for end in ["", "/*", "/*/*", "/*/Cache", "/*/Data/Cache"] {
        let path = format!("{folder}{end}");
        refuse_path(system, &path, "folder that programs share");
    }
}

#[test]
fn a_shared_folder_is_never_taken_whole() {
    for folder in [
        ".config/autostart",
        ".local/bin",
        ".local/lib",
        ".local/share",
        ".local/share/applications",
        ".local/share/fonts",
        ".local/state",
        ".var/app",
        "go/bin",
        "go/src",
    ] {
        for system in SYSTEMS {
            refuse_shared_folder(system, &format!("~/{folder}"));
        }
    }
    for folder in [
        "Application Support",
        "Caches",
        "Containers",
        "Developer",
        "Group Containers",
        "HTTPStorages",
        "Logs",
        "WebKit",
    ] {
        refuse_shared_folder("macos", &format!("~/Library/{folder}"));
    }
    for folder in [
        "~/AppData/Local",
        "~/AppData/LocalLow",
        "~/AppData/Roaming",
        "%LOCALAPPDATA%/Microsoft",
        "%LOCALAPPDATA%/Packages",
        "%LOCALAPPDATA%/Programs",
        "%APPDATA%/Microsoft",
    ] {
        refuse_shared_folder("windows", folder);
    }
}

#[test]
fn the_temporary_folder_is_reached_by_one_path_only() {
    accept_path("windows", "%LOCALAPPDATA%/Temp/*");
    for path in [
        "%LOCALAPPDATA%/Temp",
        "%LOCALAPPDATA%/temp",
        "%LOCALAPPDATA%/temp/*",
        "%LOCALAPPDATA%/Temp/*/*",
        "%LOCALAPPDATA%/Temp/*/Cache",
    ] {
        refuse_path("windows", path, "folder that programs share");
    }
}

#[test]
fn a_shared_folder_is_named_before_the_ones_inside_it() {
    for folder in [".config", ".local/share"] {
        for path in [format!("~/{folder}/*"), format!("~/{folder}/*/Cache")] {
            let expected = format!("reaches '{folder}', a folder that programs share");
            refuse_path("linux", &path, &expected);
        }
    }
    refuse_path(
        "linux",
        "~/.config/autostart",
        "reaches '.config/autostart'",
    );
    refuse_path("linux", "~/.local/share", "reaches '.local/share'");
}

#[test]
fn a_path_below_library_names_a_folder_of_a_closed_list() {
    for folder in [
        "Accounts",
        "Application Scripts",
        "Calendars",
        "Fonts",
        "Internet Plug-Ins",
        "LaunchAgents",
        "Preferences",
        "PreferencePanes",
        "QuickLook",
        "Saved Application State",
        "Services",
        "caches",
    ] {
        for end in ["", "/*", "/tool", "/tool/*"] {
            let path = format!("~/Library/{folder}{end}");
            refuse_path("macos", &path, "'Library/Caches', 'Library/Logs'");
        }
    }
    for path in [
        "~/Library/Application Support/tool/Cache",
        "~/Library/Logs/tool",
        "~/Library/WebKit/org.example.tool",
        "~/Library/HTTPStorages/org.example.tool",
        "~/Library/Group Containers/org.example.tool/Library/Caches",
        "~/Library/pnpm",
        "~/Library/pnpm/*",
        "~/Library/Android/sdk",
    ] {
        accept_path("macos", path);
    }
    accept_path("windows", "%LOCALAPPDATA%/Library/tool");
}

#[test]
fn a_wildcard_directly_below_a_shared_folder_or_above_one_is_refused() {
    for (system, path) in [
        ("linux", "~/.cache/*"),
        ("linux", "~/.config/*"),
        ("linux", "~/.config/*/Cache"),
        ("linux", "~/.local/*"),
        ("linux", "~/.local/*/tool"),
        ("linux", "~/.var/*"),
        ("linux", "~/.var/*/tool/cache"),
        ("linux", "~/snap/*"),
        ("linux", "~/snap/*/common/.cache"),
        ("linux", "~/go/*"),
        ("macos", "~/Library/*"),
        ("macos", "~/Library/*/tool"),
        ("macos", "~/Library/Containers/*/Data"),
        ("macos", "~/Library/Containers/*/Data/Library/Caches"),
        ("windows", "~/AppData/*"),
        ("windows", "~/AppData/*/tool"),
    ] {
        refuse_path(system, path, "folder that programs share");
    }
}

#[test]
fn a_folder_of_one_program_below_a_shared_one_is_accepted() {
    for path in [
        "~/.cache/tool",
        "~/.cache/tool/*",
        "~/.local/share/tool",
        "~/.var/app/org.example.Tool/cache",
        "~/snap/tool/*/.cache",
        "~/.tool/*",
        "~/.cache/{a}[b]$c",
    ] {
        accept_path("linux", path);
    }
    accept_path("macos", "~/Library/Containers/org.example.tool/Data/*");
    accept_path("macos", "~/Library/Developer/Xcode/DerivedData");
    accept_path("windows", "~/AppData/LocalLow/tool");
    accept_path("windows", "%LOCALAPPDATA%/Microsoft/Windows/INetCache");
}

#[test]
fn a_folder_of_windows_that_a_variable_names_is_written_with_it() {
    for (path, expected) in [
        ("~/AppData/Local/tool", "%LOCALAPPDATA%/"),
        ("~/AppData/local/tool/*", "%LOCALAPPDATA%/"),
        ("~/AppData/Roaming/tool", "%APPDATA%/"),
    ] {
        refuse_path("windows", path, expected);
    }
}
