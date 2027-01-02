use super::fixtures::*;
use crate::model::{Item, State, Target};
use crate::providers::docker::{
    ContainerInfo, ContainerState, ImageInfo, InUse, NetworkInfo, Snapshot, UsedNames, VolumeInfo,
};

const HOSTILE: &str = "a\u{1b}[31mb\u{202E}c\nd";

fn describe_hostile_engine(state: ContainerState) -> Snapshot {
    let hostile = || UsedNames::all(vec![HOSTILE.to_string()]);
    Snapshot {
        endpoint: describe_endpoint(HOSTILE),
        containers: vec![ContainerInfo {
            name: HOSTILE.into(),
            image: Some(HOSTILE.into()),
            image_id: Some(HOSTILE.into()),
            volumes: hostile(),
            networks: hostile(),
            compose_project: Some(HOSTILE.into()),
            ..describe_container(HOSTILE, state)
        }],
        images: vec![
            describe_tagged_image(HOSTILE, &[HOSTILE]),
            ImageInfo {
                in_use: InUse::No,
                ..describe_dangling_image(&format!("other {HOSTILE}"))
            },
        ],
        volumes: vec![VolumeInfo {
            created: Some(HOSTILE.into()),
            ..describe_volume(HOSTILE)
        }],
        networks: vec![NetworkInfo {
            name: HOSTILE.into(),
            ..describe_network(HOSTILE)
        }],
        ..describe_engine()
    }
}

fn list_shown_texts(item: &Item) -> Vec<&str> {
    let mut shown = vec![item.id.as_str(), &item.group, &item.label];
    shown.extend(item.blocked_by.iter().map(String::as_str));
    for (name, value) in &item.details {
        shown.extend([name.as_str(), value]);
    }
    if let State::Protected(reason) | State::Skipped(reason) = &item.state {
        shown.push(&reason.text);
    }
    shown
}

#[test]
fn hostile_names_are_cleaned_where_they_are_shown() {
    for state in [ContainerState::Exited, ContainerState::Running] {
        let plan = plan(&describe_hostile_engine(state));
        assert_eq!(plan.items.len(), 5);
        for text in plan.items.iter().flat_map(list_shown_texts) {
            let is_hostile = |character: char| character.is_control() || character == '\u{202E}';
            assert!(!text.contains(is_hostile), "{text:?}");
        }
    }
}

#[test]
fn hostile_names_are_kept_as_they_are_for_the_removal() {
    let plan = plan(&describe_hostile_engine(ContainerState::Exited));
    let mut raw = Vec::new();
    for item in &plan.items {
        let Target::Docker {
            id, refs, created, ..
        } = &item.target
        else {
            panic!("only engine objects are listed");
        };
        raw.extend(
            [Some(id), refs.first(), created.as_ref()]
                .into_iter()
                .flatten(),
        );
    }
    let kept = raw.iter().filter(|text| **text == HOSTILE).count();
    assert_eq!(kept, 6);
}
