use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastRun {
    NeverStarted,
    Ended {
        started: Option<SystemTime>,
        finished: Option<SystemTime>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerConsent {
    OnlyStopped(LastRun),
    EvenRunning,
}

impl LastRun {
    pub fn is_dated(self) -> bool {
        match self {
            Self::NeverStarted => true,
            Self::Ended { finished, .. } => finished.is_some(),
        }
    }

    pub fn is_surely_the_same(self, other: Self) -> bool {
        self.is_dated() && self == other
    }
}

#[cfg(test)]
mod tests;
