use crate::applications::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OwnerCommand {
    AptClean,
    DnfClean,
    ZypperClean,
    PacmanCache,
    ApkCacheClean,
    JournalVacuum,
    SnapOldRevisions,
    FlatpakUnused,
    FlatpakUnusedOfTheUser,
    NixGarbage,
    RpmOstreeClean,
    UvCacheClean,
    PnpmStorePrune,
    ComponentStore,
    RecycleBin,
    SystemCaches,
    WindowsTemp,
    AptRemove,
    DnfRemove,
    ZypperRemove,
    PacmanRemove,
    SnapRemove,
    FlatpakUninstall,
    FlatpakUninstallOfTheUser,
    BrewUninstallCask,
    LaunchctlBootout,
    RegisteredUninstaller,
    MsiRemove,
    StoreRemove,
}

impl OwnerCommand {
    pub const CLEANING: [Self; 17] = [
        Self::AptClean,
        Self::DnfClean,
        Self::ZypperClean,
        Self::PacmanCache,
        Self::ApkCacheClean,
        Self::JournalVacuum,
        Self::SnapOldRevisions,
        Self::FlatpakUnused,
        Self::FlatpakUnusedOfTheUser,
        Self::NixGarbage,
        Self::RpmOstreeClean,
        Self::UvCacheClean,
        Self::PnpmStorePrune,
        Self::ComponentStore,
        Self::RecycleBin,
        Self::SystemCaches,
        Self::WindowsTemp,
    ];
    pub const UNINSTALLING: [Self; 12] = [
        Self::AptRemove,
        Self::DnfRemove,
        Self::ZypperRemove,
        Self::PacmanRemove,
        Self::SnapRemove,
        Self::FlatpakUninstall,
        Self::FlatpakUninstallOfTheUser,
        Self::BrewUninstallCask,
        Self::LaunchctlBootout,
        Self::RegisteredUninstaller,
        Self::MsiRemove,
        Self::StoreRemove,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::AptClean => "apt-clean",
            Self::DnfClean => "dnf-clean",
            Self::ZypperClean => "zypper-clean",
            Self::PacmanCache => "pacman-cache",
            Self::ApkCacheClean => "apk-cache-clean",
            Self::JournalVacuum => "journal-vacuum",
            Self::SnapOldRevisions => "snap-old-revisions",
            Self::FlatpakUnused => "flatpak-unused",
            Self::FlatpakUnusedOfTheUser => "flatpak-unused-user",
            Self::NixGarbage => "nix-garbage",
            Self::RpmOstreeClean => "rpm-ostree-clean",
            Self::UvCacheClean => "uv-cache-clean",
            Self::PnpmStorePrune => "pnpm-store-prune",
            Self::ComponentStore => "component-store",
            Self::AptRemove => "apt-remove",
            Self::DnfRemove => "dnf-remove",
            Self::ZypperRemove => "zypper-remove",
            Self::PacmanRemove => "pacman-remove",
            Self::SnapRemove => "snap-remove",
            Self::FlatpakUninstall => "flatpak-uninstall",
            Self::FlatpakUninstallOfTheUser => "flatpak-uninstall-user",
            Self::BrewUninstallCask => "brew-uninstall-cask",
            Self::LaunchctlBootout => "launchctl-bootout",
            Self::RegisteredUninstaller => "registered-uninstaller",
            Self::MsiRemove => "msi-remove",
            Self::StoreRemove => "store-remove",
            Self::RecycleBin => "recycle-bin",
            Self::SystemCaches => "system-caches",
            Self::WindowsTemp => "windows-temp",
        }
    }

    pub fn find_cleaning(name: &str) -> Option<Self> {
        let mut commands = Self::CLEANING.into_iter();
        commands.find(|command| command.name() == name)
    }

    pub fn uninstalls(self) -> bool {
        self.find_source().is_some()
    }

    pub fn find_source(self) -> Option<Source> {
        match self {
            Self::AptRemove => Some(Source::Apt),
            Self::DnfRemove => Some(Source::Dnf),
            Self::ZypperRemove => Some(Source::Zypper),
            Self::PacmanRemove => Some(Source::Pacman),
            Self::SnapRemove => Some(Source::Snap),
            Self::FlatpakUninstall => Some(Source::Flatpak { user: false }),
            Self::FlatpakUninstallOfTheUser => Some(Source::Flatpak { user: true }),
            Self::BrewUninstallCask => Some(Source::Cask),
            Self::LaunchctlBootout => Some(Source::Bundle),
            Self::RegisteredUninstaller | Self::MsiRemove => Some(Source::Registered),
            Self::StoreRemove => Some(Source::Store),
            Self::AptClean
            | Self::DnfClean
            | Self::ZypperClean
            | Self::PacmanCache
            | Self::ApkCacheClean
            | Self::JournalVacuum
            | Self::SnapOldRevisions
            | Self::FlatpakUnused
            | Self::FlatpakUnusedOfTheUser
            | Self::NixGarbage
            | Self::RpmOstreeClean
            | Self::UvCacheClean
            | Self::PnpmStorePrune
            | Self::ComponentStore
            | Self::RecycleBin
            | Self::SystemCaches
            | Self::WindowsTemp => None,
        }
    }

    pub fn find_uninstalling(source: Source) -> Option<Self> {
        let mut commands = Self::UNINSTALLING.into_iter();
        commands.find(|command| command.find_source() == Some(source))
    }
}
