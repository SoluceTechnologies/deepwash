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
    CondaClean,
    BrewCleanup,
    ComponentStore,
}

impl OwnerCommand {
    pub const ALL: [Self; 16] = [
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
        Self::CondaClean,
        Self::BrewCleanup,
        Self::ComponentStore,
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
            Self::CondaClean => "conda-clean",
            Self::BrewCleanup => "brew-cleanup",
            Self::ComponentStore => "component-store",
        }
    }

    pub fn find(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.name() == name)
    }
}
