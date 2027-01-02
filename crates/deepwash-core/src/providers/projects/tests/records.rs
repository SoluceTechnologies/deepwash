pub const NPM: &str = r#"{
  "name": "root",
  "lockfileVersion": 3,
  "requires": true,
  "packages": {
    "node_modules/app": {
      "resolved": "packages/app",
      "link": true
    },
    "node_modules/left": {
      "version": "1.0.0",
      "resolved": "file:left1.tgz",
      "integrity": "sha512-wR0KVz7FdXwRrI0k"
    },
    "packages/app": {
      "version": "1.0.0",
      "dependencies": {
        "left": "file:../../left2.tgz"
      }
    },
    "packages/app/node_modules/left": {
      "version": "2.0.0",
      "resolved": "file:left2.tgz",
      "integrity": "sha512-H8yuyeew8GjPFwBY"
    }
  }
}
"#;

pub const NPM_PROJECT: &str = r#"{"lockfileVersion": 3, "packages": {
    "node_modules/left": {"dev": true},
    "node_modules/left/node_modules/deep": {},
    "node_modules/@scope/right": {"peer": true}
}}"#;

pub const PNPM: &str = "lockfileVersion: '9.0'

settings:
  autoInstallPeers: true
  excludeLinksFromLockfile: false

importers:

  .: {}

  packages/app:
    dependencies:
      left:
        specifier: file:../../left.tgz
        version: file:left.tgz

packages:

  left@file:left.tgz:
    resolution: {integrity: sha512-wR0KVz7FdXwRrI0k, tarball: file:left.tgz}
    version: 1.0.0

snapshots:

  left@file:left.tgz: {}
";

pub const NPM_LINKED: &str = r#"{
  "lockfileVersion": 3,
  "requires": true,
  "packages": {
    "node_modules/.store/deep@1.0.0-Ue1Xw5V5YI5G23GoPo8jfw": {},
    "node_modules/.store/deep@1.0.0-Ue1Xw5V5YI5G23GoPo8jfw/node_modules/deep": {
      "version": "1.0.0",
      "resolved": "file:../tars2/left.tgz",
      "integrity": "sha512-pXt7HpB0OIHLItR6"
    },
    "packages/app": {
      "version": "1.0.0",
      "dependencies": {
        "left": "file:../../../tars2/left.tgz"
      }
    },
    "packages/app/node_modules/left": {
      "resolved": "node_modules/.store/deep@1.0.0-Ue1Xw5V5YI5G23GoPo8jfw/node_modules/deep",
      "link": true
    },
    "packages/other": {
      "version": "1.0.0",
      "dependencies": {
        "left": "file:../../../tars2/left.tgz"
      }
    },
    "packages/other/node_modules/left": {
      "resolved": "node_modules/.store/deep@1.0.0-Ue1Xw5V5YI5G23GoPo8jfw/node_modules/deep",
      "link": true
    }
  }
}
"#;

pub const PNPM_FETCHED: &str = "lockfileVersion: '9.0'

settings:
  autoInstallPeers: true
  excludeLinksFromLockfile: false

importers:

  .: {}

  packages/app:
    dependencies:
      left:
        specifier: file:../../../tars2/left.tgz
        version: deep@file:../tars2/left.tgz

  packages/other:
    dependencies:
      left:
        specifier: file:../../../tars2/left.tgz
        version: deep@file:../tars2/left.tgz

packages:

  deep@file:../tars2/left.tgz:
    resolution: {integrity: sha512-pXt7HpB0OIHLItR6, tarball: file:../tars2/left.tgz}
    version: 1.0.0

snapshots:

  deep@file:../tars2/left.tgz: {}
";
