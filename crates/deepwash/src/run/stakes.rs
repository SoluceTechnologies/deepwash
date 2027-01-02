use std::ops::Add;

use deepwash_core::model::{ContainerConsent, DockerKind, Item, Size, Target};

use super::{EngineSummary, Findings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stakes {
    pub own_files: Option<Size>,
    pub running: usize,
    pub volumes: usize,
    pub with_a_password: usize,
}

impl Stakes {
    pub fn read(findings: &Findings) -> Self {
        let ticked_of = |is_wanted: fn(&Item) -> bool| {
            let items = findings
                .plan
                .items
                .iter()
                .filter(move |item| is_wanted(item));
            items.filter(|item| findings.selection.holds(item))
        };
        let containers = ticked_of(|item| find_kind(item) == Some(DockerKind::Container));
        let volumes = ticked_of(|item| find_kind(item) == Some(DockerKind::Volume));
        Self {
            own_files: containers.map(|item| item.size).reduce(Size::add),
            running: ticked_of(runs_now).count(),
            volumes: volumes.count(),
            with_a_password: ticked_of(|item| item.target.needs_a_password()).count(),
        }
    }
}

pub fn find_kind(item: &Item) -> Option<DockerKind> {
    match &item.target {
        Target::Docker { kind, .. } => Some(*kind),
        Target::Path { .. } | Target::Owner { .. } | Target::Report { .. } => None,
    }
}

pub fn is_at(item: &Item, wanted: &EngineSummary) -> bool {
    match &item.target {
        Target::Docker { engine, .. } => *engine == wanted.address,
        Target::Path { .. } | Target::Owner { .. } | Target::Report { .. } => false,
    }
}

fn runs_now(item: &Item) -> bool {
    let Target::Docker { consent, .. } = &item.target else {
        return false;
    };
    *consent == Some(ContainerConsent::EvenRunning)
}
