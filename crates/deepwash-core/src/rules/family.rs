use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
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
