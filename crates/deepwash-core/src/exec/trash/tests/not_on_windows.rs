use crate::exec::trash::{Trash, TrashError};
use crate::model::Method;
use crate::platform::{Dirs, metadata};
use crate::safety::tests::fixtures::{TemporaryHome, with_method};

#[test]
fn nothing_goes_to_the_recycle_bin_and_the_reason_says_what_to_do() {
    let home = TemporaryHome::new();
    home.create_file("Downloads/setup.pkg");
    let file = home.dirs.home.join("Downloads").join("setup.pkg");
    let item = with_method(home.describe(&file), Method::Trash);
    let cleared = home.open_gate().check(&item).unwrap();
    let identity = metadata(&file).unwrap().identity;
    for dirs in [home.dirs.clone(), Dirs::from_env().unwrap()] {
        let trash = Trash::of_this_account(&dirs);
        let error = trash.take(&cleared).unwrap_err();
        assert!(matches!(error, TrashError::NotAccepted { .. }), "{error}");
        let message = error.to_string();
        assert!(message.contains("not available on Windows"), "{message}");
        assert!(message.contains("Use the file manager"), "{message}");
        let forecast = trash.explain_why_it_stays(&file, &identity);
        assert_eq!(forecast, Some(message));
        assert!(file.exists());
    }
}
