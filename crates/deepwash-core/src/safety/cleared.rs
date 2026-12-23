use crate::model::Target;

#[must_use = "a clearance is only useful to the removal that follows it"]
#[derive(Debug, PartialEq, Eq)]
pub struct Cleared {
    target: Target,
}

impl Cleared {
    pub(super) fn new(target: Target) -> Self {
        Self { target }
    }

    pub fn target(&self) -> &Target {
        &self.target
    }
}
