mod binary_lists;
mod bundles;
mod casks;
mod last_use;
mod nested;

use crate::applications::tests::machine::TestMachine;

fn add_bundle(machine: &TestMachine, place: &str, identifier: &str) {
    let information = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{identifier}</string>
<key>CFBundleShortVersionString</key><string>2.1</string>
<key>CFBundleDocumentTypes</key><array><dict/></array>
</dict></plist>"#
    );
    machine.write(&format!("{place}/Contents/Info.plist"), information);
}
