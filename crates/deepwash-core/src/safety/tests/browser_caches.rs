use std::fs;
use std::path::Path;

use super::fixtures::{
    GateOptions, TemporaryHome, describe_folder, link_to_folder, read_cleared_path,
};
use crate::safety::{Gate, Refusal};

pub const CHROME: &str = if cfg!(windows) {
    "AppData/Local/Google/Chrome/User Data"
} else if cfg!(target_os = "macos") {
    "Library/Application Support/Google/Chrome"
} else {
    ".config/google-chrome"
};

const CACHES: [&str; 4] = [
    "Default/Cache",
    "Default/Cache/Cache_Data",
    "Profile 12/Code Cache",
    "ShaderCache",
];

fn is_protected(gate: &Gate, home: &TemporaryHome, path: &Path) -> bool {
    match gate.check(&home.describe(path)) {
        Ok(_) => false,
        Err(Refusal::Protected { .. }) => true,
        Err(other) => panic!("{}: {other}", path.display()),
    }
}

fn assert_caches_are_cleared(gate: &Gate, home: &TemporaryHome, user_data: &Path) {
    for cache in CACHES {
        let folder = user_data.join(cache);
        fs::create_dir_all(&folder).unwrap();
        assert_eq!(read_cleared_path(gate, &home.describe(&folder)), folder);
    }
    for still_closed in ["Default", "Profile 12", "Default/Cookies"] {
        let folder = user_data.join(still_closed);
        fs::create_dir_all(&folder).unwrap();
        assert!(is_protected(gate, home, &folder), "{still_closed}");
    }
    assert!(is_protected(gate, home, user_data));
}

#[test]
fn a_cache_inside_a_profile_is_cleared() {
    let home = TemporaryHome::new();
    let user_data = home.create_folder(CHROME);
    assert_caches_are_cleared(&home.open_gate(), &home, &user_data);
}

#[test]
fn a_cache_is_cleared_in_the_home_of_the_environment_and_in_the_one_of_the_account() {
    let mut home = TemporaryHome::new();
    let account_home = home.dirs.home.clone();
    home.create_folder(CHROME);
    home.create_folder(&format!("work/other/{CHROME}"));
    home.dirs.home = home.path("work/other");
    let gate = home.build_gate(GateOptions {
        account_home: Some(account_home.clone()),
        ..GateOptions::default()
    });
    let variable_home = home.dirs.home.clone();
    home.dirs.home = account_home;
    for user_data in [home.path(CHROME), variable_home.join(CHROME)] {
        assert_caches_are_cleared(&gate, &home, &user_data);
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn a_cache_is_cleared_in_a_profile_moved_by_a_variable() {
    let home = TemporaryHome::new();
    let (variable, value, user_data) = if cfg!(windows) {
        (
            "LOCALAPPDATA",
            "disk/local",
            "disk/local/Google/Chrome/User Data",
        )
    } else {
        ("CHROME_USER_DATA_DIR", "disk/chrome", "disk/chrome")
    };
    home.create_folder(user_data);
    let gate = home.build_gate(GateOptions {
        variables: vec![(variable, home.path(value))],
        ..GateOptions::default()
    });
    assert_caches_are_cleared(&gate, &home, &home.path(user_data));
}

#[test]
fn a_cache_is_cleared_when_the_whole_user_data_folder_is_a_link() {
    let home = TemporaryHome::new();
    let real = home.create_folder("disk/chrome");
    home.create_folder("disk/chrome/Default/Cache");
    let link = home.path(CHROME);
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    link_to_folder(&real, &link);
    let gate = home.open_gate();
    assert_caches_are_cleared(&gate, &home, &real);
    let through_the_link = home.describe(&link.join("Default/Cache"));
    assert_eq!(
        read_cleared_path(&gate, &through_the_link),
        real.join("Default/Cache")
    );
}

#[test]
fn a_cache_that_holds_a_protected_name_is_refused() {
    let home = TemporaryHome::new();
    let secret = home.create_folder(&format!("{CHROME}/Default/Cache/.ssh"));
    let gate = home.open_gate();
    for path in [secret.as_path(), secret.parent().unwrap()] {
        assert!(is_protected(&gate, &home, path), "{}", path.display());
    }
}

#[test]
fn a_link_that_leads_into_or_out_of_an_open_cache_is_refused() {
    let home = TemporaryHome::new();
    let locate = |below: &str| home.path(&format!("{CHROME}/{below}"));
    for folder in ["Default/Cache", "Default/Extensions/Cache/x"] {
        home.create_folder(&format!("{CHROME}/{folder}"));
    }
    home.create_folder("Documents/Cache/letters");
    home.create_folder("projects");
    let links = [
        (home.path("projects/browser"), home.path(CHROME)),
        (home.path("projects/profile"), locate("Default")),
        (home.path("projects/cache"), locate("Default/Cache")),
        (locate("Profile 1"), locate("Default/Extensions")),
        (locate("Profile 2"), home.path("Documents")),
        (locate("ShaderCache"), home.path("Documents/Cache")),
    ];
    for (link, target) in &links {
        link_to_folder(target, link);
    }
    home.create_folder(&format!("{CHROME}/Default/Cache/x"));
    let gate = home.open_gate();
    for path in [
        home.path("projects/browser/Default/Cache"),
        home.path("projects/profile/Cache"),
        home.path("projects/cache/x"),
        locate("Profile 1/Cache"),
        locate("Profile 2/Cache"),
        locate("ShaderCache/letters"),
    ] {
        assert!(is_protected(&gate, &home, &path), "{}", path.display());
    }
    assert!(!is_protected(&gate, &home, &locate("Default/Cache")));
}

#[test]
fn a_mount_between_the_item_and_the_user_data_folder_is_refused_whatever_the_root() {
    let home = TemporaryHome::new();
    let inside = home.create_folder(&format!("{CHROME}/Default/Cache/x/y/Network"));
    let user_data = home.path(CHROME);
    let check = |mounted: &str, root: &Path| {
        let gate = home.build_gate(GateOptions {
            mounted: vec![user_data.join(mounted)],
            ..GateOptions::default()
        });
        gate.check(&describe_folder(&inside, root))
    };
    let roots = inside.ancestors().skip(1);
    for root in roots.take_while(|root| root.starts_with(&user_data)) {
        for mounted in [
            "Default/Cache/x/y",
            "Default/Cache/x",
            "Default/Cache",
            "Default",
        ] {
            let outcome = check(mounted, root);
            let is_refused = matches!(outcome, Err(Refusal::MountInside { .. }));
            assert!(is_refused, "{mounted} {}: {outcome:?}", root.display());
        }
        assert!(check("", root).is_ok(), "{}", root.display());
    }
    assert!(check("", &home.dirs.home).is_err());
}

#[test]
fn a_user_data_folder_made_after_the_gate_opened_stays_closed() {
    let home = TemporaryHome::new();
    let gate = home.open_gate();
    let cache = home.create_folder(&format!("{CHROME}/Default/Cache"));
    assert!(is_protected(&gate, &home, &cache));
}

#[test]
fn a_cache_written_through_a_home_that_is_a_link_is_refused_and_its_real_path_cleared() {
    let mut home = TemporaryHome::new();
    let cache = format!("{CHROME}/Default/Cache");
    let real_cache = home.create_folder(&cache);
    let real_home = home.dirs.home.clone();
    let link = home.outer_folder().join("link-to-home");
    link_to_folder(&real_home, &link);
    home.dirs.home = link.clone();
    let gate = home.open_gate();
    let through_the_link = describe_folder(&link.join(&cache), &real_home);
    let outcome = gate.check(&through_the_link);
    assert!(matches!(outcome, Err(Refusal::Protected { .. })));
    let real_item = describe_folder(&real_cache, &real_home);
    assert_eq!(read_cleared_path(&gate, &real_item), real_cache);
}

#[test]
fn the_keep_list_wins_over_an_open_cache() {
    for kept in ["", "Default", "Default/Cache", "Default/Cache/x"] {
        let home = TemporaryHome::new();
        let cache = home.create_folder(&format!("{CHROME}/Default/Cache"));
        let gate = home.build_gate(GateOptions {
            keep: vec![home.path(CHROME).join(kept)],
            ..GateOptions::default()
        });
        let outcome = gate.check(&home.describe(&cache));
        assert!(matches!(outcome, Err(Refusal::Kept { .. })), "{kept}");
    }
}

#[test]
fn a_cache_in_another_letter_case_is_refused() {
    let home = TemporaryHome::new();
    let other_case = home.create_folder(&format!("{CHROME}/Default/cache"));
    assert!(is_protected(&home.open_gate(), &home, &other_case));
}

#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_unicode_opens_nothing() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let home = TemporaryHome::new();
    let profile = home.create_folder(&format!("{CHROME}/Default"));
    let gate = home.open_gate();
    for below in [b"\xff".as_slice(), b"Cache/\xff", b"Cache\xff"] {
        let folder = profile.join(OsStr::from_bytes(below));
        fs::create_dir_all(&folder).unwrap();
        assert!(is_protected(&gate, &home, &folder), "{below:?}");
    }
}
