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
