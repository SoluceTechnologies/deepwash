use std::ops::Add;

use deepwash_core::model::{ContainerConsent, DockerKind, Item, Size, Target};

use super::{EngineSummary, Findings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stakes {
    pub own_files: Option<Size>,
    pub running: usize,
    pub volumes: usize,
}

impl Stakes {
    pub fn read(findings: &Findings) -> Self {
        let ticked = || findings.iterate_ticked();
        let is_of = |item: &&Item, wanted| find_kind(item) == Some(wanted);
        let containers = ticked().filter(|item| is_of(item, DockerKind::Container));
        Self {
            own_files: containers.map(|item| item.size).reduce(Size::add),
            running: ticked().filter(|item| runs_now(item)).count(),
            volumes: ticked()
                .filter(|item| is_of(item, DockerKind::Volume))
                .count(),
        }
    }
}

pub fn find_kind(item: &Item) -> Option<DockerKind> {
    match &item.target {
        Target::Docker { kind, .. } => Some(*kind),
        Target::Path { .. } => None,
    }
}

pub fn is_at(item: &Item, wanted: &EngineSummary) -> bool {
    match &item.target {
        Target::Docker { engine, .. } => *engine == wanted.address,
        Target::Path { .. } => false,
    }
}

fn runs_now(item: &Item) -> bool {
    let Target::Docker { consent, .. } = &item.target else {
        return false;
    };
    *consent == Some(ContainerConsent::EvenRunning)
}
