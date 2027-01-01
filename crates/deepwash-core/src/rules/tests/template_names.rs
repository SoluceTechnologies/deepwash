use super::templates::{accept_application, refuse_application, refuse_template};

const NAMES_WITH_DATA: [&str; 42] = [
    "Accounts",
    "BackgroundFetch",
    "Backups",
    "Bookmarks",
    "CacheStorage",
    "Cookies",
    "Crash Reports",
    "Crashpad",
    "Extension State",
    "Extensions",
    "Favicons",
    "File System",
    "FileSystem",
    "History",
    "IndexedDB",
    "Local Extension Settings",
    "Local State",
    "Local Storage",
    "Login Data",
    "Login Data For Account",
    "Managed Extension Settings",
    "Network",
    "Partitions",
    "Preferences",
    "ScriptCache",
    "Secure Preferences",
    "Service Worker",
    "Session Storage",
    "Sessions",
    "Snapshots",
    "Storage",
    "Sync Data",
    "Sync Extension Settings",
    "Top Sites",
    "User",
    "Web Applications",
    "Web Data",
    "WebStorage",
    "Workspaces",
    "blob_storage",
    "databases",
    "optimization_guide_model_store",
];

#[test]
fn a_template_never_names_cookies_or_storage() {
    for name in NAMES_WITH_DATA {
        let spellings = [name.to_string(), name.to_lowercase(), name.to_uppercase()];
        for name in spellings {
            for folder in [
                name.clone(),
                format!("*/{name}"),
                format!("{name}/Cache"),
                format!("{name}/*/Cache"),
                format!("Cache/{name}"),
            ] {
                let folders = format!("['*/GPUCache', '{folder}']");
                for key in ["user_data", "cache_root"] {
                    refuse_template(&[(key, &folders)], "may hold sessions, settings");
                }
            }
        }
    }
}

#[test]
fn a_template_names_only_folders_of_the_closed_list() {
    for folder in [
        "",
        "*",
        "**",
        "*/",
        "*/*",
        "*/*/Cache",
        "**/Cache",
        "/Cache",
        "Cache/",
        "Cache/*",
        "../Cache",
        "Default/Cache",
        "cache",
        "Cache2",
        "Media Cache",
        "CachedData",
        "CachedExtensionVSIXs",
        "logs",
    ] {
        let folders = format!("['*/GPUCache', '{folder}']");
        for key in ["user_data", "cache_root"] {
            refuse_template(&[(key, &folders)], "is not a cache folder that");
        }
    }
}

#[test]
fn a_template_names_each_folder_once_and_one_at_least() {
    refuse_template(&[("user_data", "[]")], "'user_data' names no cache folder");
    for key in ["user_data", "cache_root"] {
        let folders = "['Cache', '*/Cache', 'Cache']";
        refuse_template(&[(key, folders)], "the cache folder 'Cache' stands twice");
    }
}

#[test]
fn an_application_never_has_its_folder_inside_data() {
    for name in NAMES_WITH_DATA {
        for name in [name.to_string(), name.to_lowercase()] {
            for folder in [
                format!("~/.config/editor/{name}"),
                format!("~/.config/editor/{name}/inside"),
            ] {
                let folders = format!("['{folder}']");
                for key in ["user_data.linux", "cache_root.linux"] {
                    refuse_application(&[(key, &folders)], "may hold sessions, settings");
                }
            }
        }
    }
    accept_application(&[("user_data.linux", "['~/.config/editor/User Data']")]);
}
