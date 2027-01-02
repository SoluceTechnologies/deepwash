use super::draft::Draft;
use super::reason::Reason;
use super::users::Users;
use crate::model::{DockerKind, Risk, Size};
use crate::providers::docker::{NetworkInfo, Snapshot};

const SECTION: &str = "Networks";
const A_NETWORK_TAKES_NO_SPACE: Size = Size::Exact(0);

pub fn draft_networks(snapshot: &Snapshot) -> Vec<Draft> {
    let users = Users::of_networks(snapshot);
    let networks = snapshot.networks.iter();
    networks
        .filter(|network| !network.builtin)
        .map(|network| draft_network(network, &users))
        .collect()
}

fn draft_network(network: &NetworkInfo, users: &Users) -> Draft {
    let label = network.name.clone();
    let mut draft = Draft::new(DockerKind::Network, &network.id, SECTION, label);
    draft.size = A_NETWORK_TAKES_NO_SPACE;
    users.judge(
        &mut draft,
        (network.in_use, network.used_elsewhere),
        &[&network.id, &network.name],
    );
    if draft.may_be_ticked() {
        draft.risk = Risk::Costly;
    }
    draft.doubts.push(Reason::SettingsWouldBeLost);
    draft
}
