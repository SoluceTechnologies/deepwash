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
