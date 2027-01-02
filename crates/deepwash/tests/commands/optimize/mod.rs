mod doing;
mod listing;

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::made_up_system::MadeUpSystem;

pub const UPDATE: &str = "echo \"$1\" >> \"$SYSTEM/updated.log\"; echo 2.4 > \"$1/version\"";
pub const ONE_FAILED: &str = "echo 'acme.service loaded failed failed Acme'";

pub fn add_a_file_type(system: &MadeUpSystem) -> PathBuf {
    system.add_program("user-bin/update-mime-database", UPDATE);
    system.add_program("usr/bin/systemctl", ONE_FAILED);
    system.add_program("user-bin/resolvectl", "echo ran > \"$SYSTEM/names.log\"");
    for folder in ["run/systemd/system", "run/systemd/resolve"] {
        fs::create_dir_all(system.root.join(folder)).unwrap();
    }
    let types = system.home.locate(&[".local", "share", "mime"]);
    fs::create_dir_all(types.join("packages")).unwrap();
    fs::write(types.join("packages").join("acme.xml"), "<mime-info/>").unwrap();
    types
}

pub fn find<'a>(document: &'a Value, list: &str, id: &str) -> &'a Value {
    let mut items = document[list].as_array().unwrap().iter();
    let item = items.find(|item| item["id"] == id);
    item.unwrap_or_else(|| panic!("no {id} in {document:#}"))
}
