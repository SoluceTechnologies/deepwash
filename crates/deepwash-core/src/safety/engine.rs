use super::checks::{check_is_available, refuse_target};
use super::{Cleared, ForcePermit, Gate, Refusal};
use crate::model::{ContainerConsent, DockerKind, InUse, Item, LastRun, Target};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveState {
    Stopped(LastRun),
    Running,
    BeingRemoved,
    Listed(InUse),
    Unclear,
    NoLongerListed,
    Gone,
    NotApplicable,
}

impl Gate {
    pub(crate) fn check_engine(&self, item: &Item, live: &LiveState) -> Result<Cleared, Refusal> {
        check_is_available(item)?;
        let label = item.label.clone();
        let Target::Docker {
            kind,
            id,
            consent,
            used_elsewhere,
            ..
        } = &item.target
        else {
            return Err(refuse_target(item));
        };
        if let Some(sandbox) = self.sandbox() {
            return Err(Refusal::OutsideSandbox {
                label,
                sandbox: sandbox.to_path_buf(),
            });
        }
        let may_force = match kind {
            DockerKind::Container => check_container(*consent, *live, label)?,
            DockerKind::BuildCache => check_cache(*live, label)?,
            _ => check_used_object(*used_elsewhere, *live, label)?,
        };
        self.ask_guards(item)?;
        let cleared = Cleared::new(item.target.clone(), &[]);
        Ok(match may_force {
            MayForce::Yes => cleared.with_force(ForcePermit::grant(id)),
            MayForce::No => cleared,
        })
    }
}

enum MayForce {
    Yes,
    No,
}

fn check_container(
    consent: Option<ContainerConsent>,
    live: LiveState,
    label: String,
) -> Result<MayForce, Refusal> {
    match (live, consent) {
        (LiveState::Gone, _) => Err(Refusal::EngineObjectGone { label }),
        (LiveState::BeingRemoved, _) => Err(Refusal::BeingRemoved { label }),
        (
            LiveState::Listed(_)
            | LiveState::Unclear
            | LiveState::NoLongerListed
            | LiveState::NotApplicable,
            _,
        )
        | (_, None) => Err(Refusal::UnexpectedState { label }),
        (LiveState::Running, Some(ContainerConsent::EvenRunning)) => Ok(MayForce::Yes),
        (LiveState::Running, Some(ContainerConsent::OnlyStopped(_))) => {
            Err(Refusal::Running { label })
        }
        (LiveState::Stopped(_), Some(ContainerConsent::EvenRunning)) => Ok(MayForce::No),
        (LiveState::Stopped(current), Some(ContainerConsent::OnlyStopped(shown))) => {
            if shown.is_surely_the_same(current) {
                Ok(MayForce::No)
            } else if shown.is_dated() && current.is_dated() {
                Err(Refusal::RanSinceTheScan { label })
            } else {
                Err(Refusal::LastRunUnknown { label })
            }
        }
    }
}

fn check_used_object(shown: InUse, live: LiveState, label: String) -> Result<MayForce, Refusal> {
    match live {
        LiveState::Listed(InUse::Yes) => Err(Refusal::InUse { label }),
        LiveState::Listed(current) if current > shown => Err(Refusal::UseUnclear { label }),
        LiveState::Listed(_) => Ok(MayForce::No),
        LiveState::Gone => Err(Refusal::EngineObjectGone { label }),
        LiveState::NoLongerListed => Err(Refusal::NoLongerListed { label }),
        _ => Err(Refusal::UnexpectedState { label }),
    }
}

fn check_cache(live: LiveState, label: String) -> Result<MayForce, Refusal> {
    match live {
        LiveState::NotApplicable => Ok(MayForce::No),
        _ => Err(Refusal::UnexpectedState { label }),
    }
}
