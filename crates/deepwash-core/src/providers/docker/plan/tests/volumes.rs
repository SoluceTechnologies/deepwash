use super::fixtures::*;
use crate::model::{Risk, Size, Target, Weight};
use crate::providers::docker::{InUse, Snapshot, VolumeInfo};

fn plan_volumes(volumes: Vec<VolumeInfo>) -> crate::model::Plan {
    plan(&Snapshot {
        volumes,
        ..describe_engine()
    })
}

#[test]
fn volume_is_never_ticked() {
    let anonymous = VolumeInfo {
        anonymous: true,
        ..describe_volume("0123")
    };
    let plan = plan_volumes(vec![describe_volume("data"), anonymous]);
    for (id, group) in [
        ("volume:data@default", "Named volumes (default)"),
        ("volume:0123@default", "Anonymous volumes (default)"),
    ] {
        assert_not_ticked(&plan, id, "data that exists nowhere else");
        let item = find(&plan, id);
        assert_eq!(item.reasons_not_ticked[0].weight, Weight::OnlyCopy);
        assert_eq!((item.risk, item.group.as_str()), (Risk::Data, group));
        assert_eq!(item.size, Size::Exact(50));
    }
}

#[test]
fn an_unknown_use_is_said() {
    let plan = plan_volumes(vec![VolumeInfo {
        in_use: InUse::Unknown,
        ..describe_volume("data")
    }]);
    assert_not_ticked(&plan, "volume:data@default", "whether something uses it");
}

#[test]
fn the_target_keeps_the_creation_date_as_the_engine_wrote_it() {
    let plan = plan_volumes(vec![describe_volume("data")]);
    let item = find(&plan, "volume:data@default");
    let Target::Docker { id, created, .. } = &item.target else {
        panic!("a volume is an engine object");
    };
    assert_eq!(id, "data");
    assert_eq!(created.as_deref(), Some("2025-10-01T10:00:00Z"));
    assert_eq!(read_detail(item, "Created"), Some("2025-10-01 10:00 UTC"));
}

#[test]
fn a_volume_that_could_not_be_recognised_later_says_so() {
    let plan = plan_volumes(vec![VolumeInfo {
        created: None,
        created_at: None,
        ..describe_volume("data")
    }]);
    assert_not_ticked(&plan, "volume:data@default", "would be refused");
}
