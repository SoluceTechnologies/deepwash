use super::Source;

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
