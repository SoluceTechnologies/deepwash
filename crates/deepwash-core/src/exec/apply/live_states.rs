use super::panics::turn_panic_into_failure;
use super::unfinished::Unfinished;
use crate::exec::engine::{CurrentUses, EngineError, EngineOps};
use crate::journal::Outcome;
use crate::model::{CancelToken, DockerKind, Target};
use crate::safety::LiveState;

#[derive(Default)]
pub struct LiveStates {
    uses: Option<Result<CurrentUses, Unfinished>>,
}

impl LiveStates {
    pub fn prepare(&mut self, engine: &dyn EngineOps, target: &Target, cancel: &CancelToken) {
        let is_known = self.uses.is_some() && !loses_names_one_by_one(target);
        if is_known || !is_used_by_containers(engine, target) {
            return;
        }
        let read = || engine.read_uses(cancel).map_err(explain);
        self.uses = Some(turn_panic_into_failure(read));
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
    matches!(target, Target::Docker { refs, .. } if refs.len() > 1)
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
