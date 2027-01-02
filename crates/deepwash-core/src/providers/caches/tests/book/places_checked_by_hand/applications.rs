pub const PLACES_OF_APPLICATIONS: &[(&str, &str)] = &[
    (
        "~/.config/obs-studio/logs/*",
        "the logs of OBS Studio. The scenes and the profiles are in 'basic', beside 'logs'",
    ),
    (
        "~/.config/obs-studio/crashes/*",
        "the reports of crashes of OBS Studio. The scenes and the profiles are in 'basic'",
    ),
    (
        "~/.config/obs-studio/profiler_data/*",
        "the times that OBS Studio measured. The scenes and the profiles are in 'basic'",
    ),
    (
        "~/.var/app/com.obsproject.Studio/config/obs-studio/logs/*",
        "the logs of OBS Studio, in its Flatpak",
    ),
    (
        "~/.var/app/com.obsproject.Studio/config/obs-studio/crashes/*",
        "the reports of crashes of OBS Studio, in its Flatpak",
    ),
    (
        "~/.var/app/com.obsproject.Studio/config/obs-studio/profiler_data/*",
        "the times that OBS Studio measured, in its Flatpak",
    ),
    (
        "~/Library/Application Support/obs-studio/logs/*",
        "the logs of OBS Studio. The scenes and the profiles are in 'basic', beside 'logs'",
    ),
    (
        "~/Library/Application Support/obs-studio/crashes/*",
        "the reports of crashes of OBS Studio. The scenes and the profiles are in 'basic'",
    ),
    (
        "~/Library/Application Support/obs-studio/profiler_data/*",
        "the times that OBS Studio measured. The scenes and the profiles are in 'basic'",
    ),
    (
        "%APPDATA%/obs-studio/logs/*",
        "the logs of OBS Studio. The scenes and the profiles are in 'basic', beside 'logs'",
    ),
    (
        "%APPDATA%/obs-studio/crashes/*",
        "the reports of crashes of OBS Studio. The scenes and the profiles are in 'basic'",
    ),
    (
        "%APPDATA%/obs-studio/profiler_data/*",
        "the times that OBS Studio measured. The scenes and the profiles are in 'basic'",
    ),
    (
        "%LOCALAPPDATA%/Microsoft/Windows/INetCache/darktable",
        "the thumbnails and compiled programs of darktable. Its edits are in '%LOCALAPPDATA%/darktable'",
    ),
    (
        "%LOCALAPPDATA%/Spotify/Data",
        "songs that Spotify played or downloaded, so the rule is data. The login is beside it",
    ),
    (
        "%LOCALAPPDATA%/Spotify/Storage",
        "songs that Spotify played or downloaded, so the rule is data. The login is beside it",
    ),
    (
        "~/.minecraft/logs/*",
        "the logs of Minecraft. They hold the chat, so the rule is data. The worlds are in 'saves', beside 'logs'",
    ),
    (
        "~/Library/Application Support/minecraft/logs/*",
        "the logs of Minecraft. They hold the chat, so the rule is data. The worlds are in 'saves', beside 'logs'",
    ),
    (
        "%APPDATA%/.minecraft/logs/*",
        "the logs of Minecraft. They hold the chat, so the rule is data. The worlds are in 'saves', beside 'logs'",
    ),
    (
        "%LOCALAPPDATA%/Unity/cache/upm/db",
        "the packages that Unity downloaded from a registry",
    ),
    (
        "%LOCALAPPDATA%/Unity/cache/upm/git-lfs",
        "the large files that Unity downloaded for packages from Git",
    ),
    (
        "%LOCALAPPDATA%/Unity/cache/upm/packages",
        "the packages that an older Unity unpacked, which the page calls obsolete",
    ),
    (
        "~/.var/app/org.darktable.Darktable/cache/darktable",
        "the thumbnails and compiled programs of darktable, in its Flatpak. Its edits are in 'config/darktable'",
    ),
    (
        "~/.var/app/org.kde.kdenlive/cache/kdenlive/*/preview",
        "the previews that Kdenlive rendered, in its Flatpak. The masks of the person are in 'masks', beside 'preview'",
    ),
    (
        "~/.var/app/org.kde.kdenlive/cache/kdenlive/*/audiothumbs",
        "the pictures of sound that Kdenlive made, in its Flatpak",
    ),
    (
        "~/.var/app/org.kde.kdenlive/cache/kdenlive/*/videothumbs",
        "the pictures of clips that Kdenlive made, in its Flatpak",
    ),
];
