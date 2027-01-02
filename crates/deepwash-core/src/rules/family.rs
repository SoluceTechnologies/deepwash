use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    System,
    Apps,
    Browsers,
    Dev,
    Ai,
    Games,
    Comms,
    Media,
    Leftovers,
    Trash,
}

impl Family {
    pub fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Apps => "apps",
            Self::Browsers => "browsers",
            Self::Dev => "dev",
            Self::Ai => "ai",
            Self::Games => "games",
            Self::Comms => "comms",
            Self::Media => "media",
            Self::Leftovers => "leftovers",
            Self::Trash => "trash",
        }
    }
}
