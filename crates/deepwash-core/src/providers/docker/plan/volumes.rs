use super::draft::Draft;
use super::names::write_date;
use super::reason::Reason;
use super::users::Users;
use crate::model::DockerKind;
use crate::providers::docker::{Snapshot, VolumeInfo};

const NAMED: &str = "Named volumes";
const ANONYMOUS: &str = "Anonymous volumes";

pub fn draft_volumes(snapshot: &Snapshot) -> Vec<Draft> {
    let users = Users::of_volumes(snapshot);
    let volumes = snapshot.volumes.iter();
    volumes.map(|volume| draft_volume(volume, &users)).collect()
}

fn draft_volume(volume: &VolumeInfo, users: &Users) -> Draft {
    let section = if volume.anonymous { ANONYMOUS } else { NAMED };
    let label = volume.name.clone();
    let mut draft = Draft::new(DockerKind::Volume, &volume.name, section, label);
    draft.created.clone_from(&volume.created);
    draft.size = volume.size;
    draft.details = vec![("Created", write_date(volume.created_at))];
    draft.doubts = vec![Reason::MayHoldData];
    users.judge(
        &mut draft,
        (volume.in_use, volume.used_elsewhere),
        &[&volume.name],
    );
    if volume.created.is_none() {
        draft.doubts.push(Reason::CreationDateUnknown);
    }
    draft
}
