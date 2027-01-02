use std::path::Path;

const FOLDERS: [&str; 2] = ["usr/lib/sysimage/rpm", "var/lib/rpm"];
const DATABASES: [&str; 3] = ["rpmdb.sqlite", "Packages.db", "Packages"];

pub(crate) fn has_packages_of_rpm(root: &Path) -> bool {
    let places = FOLDERS.iter().map(|folder| root.join(folder));
    let mut databases =
        places.flat_map(|folder| DATABASES.iter().map(move |name| folder.join(name)));
    databases.any(|database| database.is_file())
}
