use super::checks::{check_is_available, refuse_target};
use super::{Cleared, Gate, Refusal};
use crate::model::{DockerKind, Item, Target};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveState {
    Stopped,
    Running,
    Gone,
    NotApplicable,
}

impl Gate {
    pub fn check_engine(&self, item: &Item, live: &LiveState) -> Result<Cleared, Refusal> {
        check_is_available(item)?;
        let label = item.label.clone();
        let Target::Docker { kind, .. } = &item.target else {
            return Err(refuse_target(item));
        };
        if let Some(sandbox) = self.sandbox() {
            return Err(Refusal::OutsideSandbox {
                label,
                sandbox: sandbox.to_path_buf(),
            });
        }
        check_live_state(*kind, *live, label)?;
        self.ask_guards(item)?;
        Ok(Cleared::new(item.target.clone(), &[]))
    }
}

fn check_live_state(kind: DockerKind, live: LiveState, label: String) -> Result<(), Refusal> {
    match (kind, live) {
        (_, LiveState::Gone) => Err(Refusal::EngineObjectGone { label }),
        (DockerKind::Container, LiveState::Stopped) => Ok(()),
        (DockerKind::Container, LiveState::Running) => Err(Refusal::Running { label }),
        (DockerKind::Container, LiveState::NotApplicable)
        | (_, LiveState::Stopped | LiveState::Running) => Err(Refusal::UnexpectedState { label }),
        (_, LiveState::NotApplicable) => Ok(()),
    }
}
