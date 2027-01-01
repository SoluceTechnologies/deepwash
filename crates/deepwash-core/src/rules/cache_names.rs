const CACHE_NAMES: [&str; 12] = [
    "Cache",
    "Code Cache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "GPUCache",
    "GPUPersistentCache",
    "GrShaderCache",
    "GraphiteDawnCache",
    "ShaderCache",
    "component_crx_cache",
    "download_cache",
    "extensions_crx_cache",
];
const NAMES_THAT_MAY_HOLD_DATA: [&str; 42] = [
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
const ENDINGS_BESIDE_A_DATABASE: [&str; 3] = ["-journal", "-wal", "-shm"];
const REPOSITORY: &str = ".git";
const IN_EACH_PROFILE: &str = "*/";

pub(super) fn is_in_each_profile(folder: &str) -> bool {
    folder.starts_with(IN_EACH_PROFILE)
}

pub(super) fn is_cache_folder(folder: &str) -> bool {
    let name = folder.strip_prefix(IN_EACH_PROFILE).unwrap_or(folder);
    CACHE_NAMES.contains(&name)
}

pub(crate) fn may_hold_data(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let mut endings = ENDINGS_BESIDE_A_DATABASE.into_iter();
    let database = endings.find_map(|ending| name.strip_suffix(ending));
    let name = database.unwrap_or(&name);
    let mut names = NAMES_THAT_MAY_HOLD_DATA.into_iter();
    name == REPOSITORY || names.any(|known| known.eq_ignore_ascii_case(name))
}

pub(super) fn find_name_that_may_hold_data(path: &str) -> Option<&'static str> {
    path.split('/').find_map(|part| {
        let mut names = NAMES_THAT_MAY_HOLD_DATA.into_iter();
        names.find(|name| name.eq_ignore_ascii_case(part))
    })
}
