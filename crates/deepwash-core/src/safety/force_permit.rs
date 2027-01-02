#[derive(Debug, PartialEq, Eq)]
pub struct ForcePermit {
    container: String,
}

impl ForcePermit {
    pub(super) fn grant(container: &str) -> Self {
        Self {
            container: container.into(),
        }
    }

    pub fn container(&self) -> &str {
        &self.container
    }
}
