use super::open_home;
use crate::platform::MadeUpProgram;
use crate::providers::caches::tests::fixtures::explain_skip;
use crate::safety::System;

#[test]
fn every_program_that_dart_starts_holds_its_packages_back() {
    for name in ["dart", "dartvm", "dartaotruntime"] {
        let mut home = open_home(System::Linux);
        home.write(".pub-cache/hosted/pub.dev/entry");
        home.programs = vec![MadeUpProgram::named(name)];
        let reason = explain_skip(&home.find_only()).to_string();
        assert!(
            reason.starts_with(&format!("{name} is running")),
            "{reason}"
        );
    }
}

#[test]
fn a_cache_of_mise_stays_while_installed_programs_are_linked_to_it() {
    let home = open_home(System::Linux);
    home.write(".cache/mise/node/remote_versions.msgpack.z");
    assert!(home.find_only().preselected);
    home.write(".cache/mise/http-tarballs/1a2b/bin/tool");
    let reason = explain_skip(&home.find_only()).to_string();
    assert!(reason.contains("it holds 'http-tarballs'"), "{reason}");
}
