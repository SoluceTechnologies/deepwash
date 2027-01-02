use std::path::Path;

use super::fixtures::choose_home;
use crate::platform::Dirs;
use crate::safety::{ProtectionForecast, System};

#[test]
fn a_place_is_judged_by_what_it_is_or_holds_and_not_by_what_is_around_it() {
    let home = choose_home(System::Windows);
    let dirs = Dirs {
        home: home.into(),
        config: format!(r"{home}\own\config").into(),
        state: format!(r"{home}\own\state").into(),
        cache: format!(r"{home}\own\cache").into(),
    };
    let forecast = ProtectionForecast::new(System::Windows, &dirs, &|_| None);
    for (place, is_found) in [
        (r"C:\", true),
        (r"C:\Users", true),
        (r"C:\Users\me", true),
        (r"c:\users\ME\", true),
        (r"C:\Users\me\own", true),
        (r"C:\Users\other", true),
        (r"C:\Users\other\Documents", true),
        (r"C:\Program Files", true),
        (r"C:\Windows", true),
        (r"C:\Program Files\App", false),
        (r"C:\Program Files (x86)\App", false),
        (r"C:\Users\me\App", false),
        (r"C:\Users\me\AppData\Local\Programs\App", false),
        (r"C:\Users\other\Documents\App", false),
        (r"D:\Games\App", false),
    ] {
        let found = forecast.find_what_it_is_or_holds(Path::new(place));
        assert_eq!(found.is_some(), is_found, "{place}: {found:?}");
    }
}
