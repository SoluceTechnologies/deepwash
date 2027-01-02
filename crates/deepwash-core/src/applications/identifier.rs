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

const VIEWS: [(RegistryView, &str); 3] = [
    (RegistryView::Machine64, "HKLM64"),
    (RegistryView::Machine32, "HKLM32"),
    (RegistryView::User, "HKCU"),
];
const AFTER_THE_VIEW: char = '\\';

impl RegistryKey {
    pub(crate) fn write(&self) -> String {
        let mut views = VIEWS.iter();
        let view = views.find(|(view, _)| *view == self.view);
        let view = view.map_or("", |(_, written)| written);
        format!("{view}{AFTER_THE_VIEW}{}", self.name)
    }

    pub(crate) fn read(text: &str) -> Option<Self> {
        let (start, name) = text.split_once(AFTER_THE_VIEW)?;
        let (view, _) = VIEWS.iter().find(|(_, written)| *written == start)?;
        let is_one_name = !name.is_empty() && !name.contains([AFTER_THE_VIEW, '\0']);
        is_one_name.then(|| Self {
            view: *view,
            name: name.into(),
        })
    }
}
