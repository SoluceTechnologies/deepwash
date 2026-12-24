use super::panics::turn_panic_into_failure;
use super::unfinished::Unfinished;
use crate::exec::engine::{CurrentUses, EngineError, EngineOps, check_identity};
use crate::journal::Outcome;
use crate::model::{CancelToken, DockerKind, Item, Target, list_names_to_remove};
use crate::safety::LiveState;

#[derive(Default)]
pub struct LiveStates {
    identity: Option<Result<Option<String>, Unfinished>>,
    uses: Option<Result<CurrentUses, Unfinished>>,
}

impl LiveStates {
    pub fn prepare(&mut self, engine: &dyn EngineOps, target: &Target, cancel: &CancelToken) {
        self.identity.get_or_insert_with(|| {
            turn_panic_into_failure(|| engine.read_identity().map_err(explain))
        });
        let is_known = self.uses.is_some() && !loses_names_one_by_one(target);
        if is_known || !is_used_by_containers(engine, target) {
            return;
        }
        let read = || engine.read_uses(cancel).map_err(explain);
        self.uses = Some(turn_panic_into_failure(read));
    }

    pub fn check_same_engine(&self, item: &Item) -> Result<(), Unfinished> {
        let current = match &self.identity {
            None => None,
            Some(Ok(identity)) => identity.as_deref(),
            Some(Err(failure)) => return Err(failure.clone()),
        };
        check_identity(&item.target, current, &item.label)
            .map_err(|refusal| Unfinished::left_whole(Outcome::Skipped(refusal.to_string())))
    }

    pub fn read(&self, engine: &dyn EngineOps, target: &Target) -> Result<LiveState, Unfinished> {
        let Target::Docker { kind, id, .. } = target else {
            return Ok(LiveState::NotApplicable);
        };
        match kind {
            DockerKind::Container => engine.container_state(id).map_err(explain),
            DockerKind::BuildCache => Ok(LiveState::NotApplicable),
            DockerKind::Image | DockerKind::Network | DockerKind::Volume => {
                self.find_use(*kind, id)
            }
        }
    }

    fn find_use(&self, kind: DockerKind, id: &str) -> Result<LiveState, Unfinished> {
        match &self.uses {
            None => Ok(LiveState::Unclear),
            Some(Err(failure)) => Err(failure.clone()),
            Some(Ok(uses)) => {
                let in_use = uses.get(&(kind, id.to_string()));
                Ok(match in_use {
                    Some(in_use) => LiveState::Listed(*in_use),
                    None if kind == DockerKind::Image => LiveState::NoLongerListed,
                    None => LiveState::Gone,
                })
            }
        }
    }
}

fn loses_names_one_by_one(target: &Target) -> bool {
    matches!(target, Target::Docker { id, refs, digests, .. }
        if list_names_to_remove(id, refs, digests).len() > 1)
}

fn is_used_by_containers(connected: &dyn EngineOps, target: &Target) -> bool {
    match target {
        Target::Docker { engine, kind, .. } => {
            engine == connected.address()
                && matches!(
                    kind,
                    DockerKind::Image | DockerKind::Network | DockerKind::Volume
                )
        }
        Target::Path { .. } => false,
    }
}

fn explain(error: EngineError) -> Unfinished {
    Unfinished::left_whole(Outcome::Failed(error.to_string()))
}
