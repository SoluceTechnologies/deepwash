use std::path::PathBuf;

#[derive(Debug, Clone, Default)]
pub(crate) struct RegistrySubkey {
    pub name: String,
    pub texts: Vec<(String, String)>,
    pub numbers: Vec<(String, u32)>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct StorePackage {
    pub family: String,
    pub full_name: String,
    pub display_name: Option<String>,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub place: Option<PathBuf>,
    pub is_an_application: bool,
    pub is_signed_as_a_part_of_windows: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RegistryValue {
    pub name: String,
    pub text: Option<String>,
}

impl RegistrySubkey {
    pub fn find_text(&self, name: &str) -> Option<&str> {
        let mut texts = self.texts.iter();
        let (_, text) = texts.find(|(known, _)| known == name)?;
        Some(text.as_str()).filter(|text| !text.trim().is_empty())
    }

    pub fn find_number(&self, name: &str) -> Option<u32> {
        let mut numbers = self.numbers.iter();
        let (_, number) = numbers.find(|(known, _)| known == name)?;
        Some(*number)
    }
}
