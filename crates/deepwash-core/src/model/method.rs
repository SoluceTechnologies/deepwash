#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Method {
    Delete,
    EmptyContents,
    Trash,
}

impl Method {
    pub(crate) fn explain_why_it_may_not_take(
        self,
        held: Self,
        is_same_place: bool,
    ) -> Option<&'static str> {
        match (self, held) {
            (Self::Trash, Self::Delete | Self::EmptyContents | Self::Trash) => None,
            (Self::EmptyContents, Self::EmptyContents) if is_same_place => None,
            (Self::Delete | Self::EmptyContents, Self::Delete) => None,
            (Self::Delete | Self::EmptyContents, Self::EmptyContents) => {
                Some("a folder that must stay")
            }
            (Self::Delete | Self::EmptyContents, Self::Trash) => Some("which must go to the Trash"),
        }
    }
}
