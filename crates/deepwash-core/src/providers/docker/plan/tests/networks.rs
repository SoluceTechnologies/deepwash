use super::fixtures::*;
use crate::model::{Risk, Selection, Size};
use crate::providers::docker::{InUse, NetworkInfo, Snapshot};

const ID: &str = "network:shop@default";

fn plan_networks(networks: Vec<NetworkInfo>) -> crate::model::Plan {
    plan(&Snapshot {
        networks,
        ..describe_engine()
    })
}

#[test]
fn builtin_networks_are_absent() {
    let networks = ["bridge", "host", "none", "podman"].map(|id| NetworkInfo {
        builtin: true,
        ..describe_network(id)
    });
    assert!(plan_networks(networks.into()).items.is_empty());
}

#[test]
fn an_unused_network_is_listed_unticked_and_frees_nothing() {
    let plan = plan_networks(vec![describe_network("shop")]);
    assert_not_ticked(&plan, ID, "its settings may be saved nowhere else");
    let item = find(&plan, ID);
    assert_eq!((item.risk, item.size), (Risk::Costly, Size::Exact(0)));
    assert_eq!(item.label, "name-of-shop");
}

#[test]
fn a_network_whose_use_is_unknown_escapes_select_all() {
    let plan = plan_networks(vec![NetworkInfo {
        in_use: InUse::Unknown,
        ..describe_network("shop")
    }]);
    assert_not_ticked(&plan, ID, "whether something uses it");
    let mut selection = Selection::default();
    selection.select_all(&plan);
    assert_eq!(selection, Selection::default());
}
