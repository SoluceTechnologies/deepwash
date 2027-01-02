use crate::exec::trash::{Trash, TrashError};
use crate::model::{DockerKind, InUse, Method};
use crate::safety::tests::fixtures::{TemporaryHome, describe_engine_object, with_method};
use crate::safety::{LiveState, Refusal};

#[test]
fn only_an_item_that_was_shown_as_going_to_the_trash_is_taken() {
    let home = TemporaryHome::new();
    let folder = home.create_folder("projects/app/target");
    let trash = Trash::made_up_in(&home.dirs.home);
    let gate = home.open_gate();
    let object = describe_engine_object(DockerKind::Image);
    let object = gate
        .check_engine(&object, &LiveState::Listed(InUse::No))
        .unwrap();
    let others = [Method::Delete, Method::EmptyContents].map(|method| {
        gate.check(&with_method(home.describe(&folder), method))
            .unwrap()
    });
    for cleared in others.into_iter().chain([object]) {
        let error = trash.take(&cleared).unwrap_err();
        assert!(
            matches!(error, TrashError::Refused(Refusal::WrongTarget { .. })),
            "{error}"
        );
    }
    assert!(folder.exists());
}
