use super::Source;
use super::names::{is_bundle_identifier, is_flatpak, is_product_code, is_snap, is_store_family};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Identifier {
    Package(String),
    BundleId(String),
    SnapName(String),
    FlatpakId(String),
    ProductCode(String),
    StoreFamily(String),
    RegistryKey(RegistryKey),
}

impl Identifier {
    pub(crate) fn is_well_formed(&self) -> bool {
        match self {
            Self::BundleId(text) => is_bundle_identifier(text),
            Self::SnapName(text) => is_snap(text),
            Self::FlatpakId(text) => is_flatpak(text),
            Self::ProductCode(text) => is_product_code(text),
            Self::StoreFamily(text) => is_store_family(text),
            Self::Package(_) | Self::RegistryKey(_) => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PackageName {
    pub source: Source,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RegistryKey {
    pub view: RegistryView,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegistryView {
    Machine64,
    Machine32,
    User,
}
