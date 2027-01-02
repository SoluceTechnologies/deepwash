use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::TouchIdError;
use super::words::{
    find_commented_rule_of_apple, find_line_that_is_not_understood, find_touch_id_line,
    has_other_rules_after, includes, is_the_rule_of_apple,
};
use crate::exec::OwnerTools;
use crate::platform::open_ordinary_file;

const FOLDER: &str = "etc/pam.d";
const FOLDER_OF_AN_ORGANISATION: &str =
    "private/var/db/ManagedConfigurationFiles/com.apple.pam/etc/pam.d";
const SUDO_POLICY: &str = "sudo";
const TEMPLATE: &str = "sudo_local.template";
const LOCAL_POLICY: &str = "sudo_local";
const MOST_BYTES: u64 = 100_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TouchIdState {
    Off,
    On,
    OnByAnotherLine(String),
    OnInSudoItself,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Managed {
    Yes,
    No,
    NotKnown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchId {
    pub state: TouchIdState,
    pub sudo: PathBuf,
    pub template: PathBuf,
    pub local: PathBuf,
    pub is_local_there: bool,
    pub line_of_apple: String,
    pub has_line_to_uncomment: bool,
    pub skips_other_rules: bool,
    pub managed: Managed,
}

pub fn read_touch_id(tools: &OwnerTools) -> Result<TouchId, TouchIdError> {
    if !tools.is_on_a_mac() {
        return Err(TouchIdError::OtherSystem);
    }
    let folder = tools.root().join(FOLDER);
    let [sudo, template, local] =
        [SUDO_POLICY, TEMPLATE, LOCAL_POLICY].map(|name| folder.join(name));
    let of_sudo = read_policy(&sudo)?.unwrap_or_default();
    let of_apple = read_policy(&template)?.unwrap_or_default();
    let line_of_apple = find_commented_rule_of_apple(&of_apple);
    let (true, Some(line_of_apple)) = (includes(&of_sudo, LOCAL_POLICY), line_of_apple) else {
        return Err(TouchIdError::NotOffered { sudo, template });
    };
    let of_local = read_policy(&local)?;
    let text = of_local.as_deref().unwrap_or_default();
    Ok(TouchId {
        state: judge(text, &of_sudo),
        is_local_there: of_local.is_some(),
        line_of_apple: line_of_apple.to_string(),
        has_line_to_uncomment: of_local.is_none() || find_commented_rule_of_apple(text).is_some(),
        skips_other_rules: has_other_rules_after(&of_sudo, LOCAL_POLICY),
        managed: find_organisation(tools.root()),
        sudo,
        template,
        local,
    })
}

fn judge(local: &str, of_sudo: &str) -> TouchIdState {
    match find_touch_id_line(local) {
        Some(line) if is_the_rule_of_apple(line) => TouchIdState::On,
        Some(line) => TouchIdState::OnByAnotherLine(line.trim().to_string()),
        None if find_touch_id_line(of_sudo).is_some() => TouchIdState::OnInSudoItself,
        None => TouchIdState::Off,
    }
}

fn find_organisation(root: &Path) -> Managed {
    let folder = root.join(FOLDER_OF_AN_ORGANISATION);
    let mut managed = Managed::No;
    for name in [SUDO_POLICY, LOCAL_POLICY] {
        match fs::symlink_metadata(folder.join(name)) {
            Ok(_) => return Managed::Yes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => managed = Managed::NotKnown,
        }
    }
    managed
}

fn read_policy(file: &Path) -> Result<Option<String>, TouchIdError> {
    let not_known = |problem: String| TouchIdError::NotKnown {
        file: file.to_path_buf(),
        problem,
    };
    let text = match read_text(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(not_known(format!("cannot be read ({error})"))),
    };
    match find_line_that_is_not_understood(&text) {
        Some(line) => Err(not_known(format!(
            "has a line that Deepwash does not understand, line {line}"
        ))),
        None => Ok(Some(text)),
    }
}

fn read_text(file: &Path) -> io::Result<String> {
    let mut text = String::new();
    let mut opened = open_ordinary_file(file)?.take(MOST_BYTES + 1);
    opened.read_to_string(&mut text)?;
    if text.len() as u64 > MOST_BYTES {
        return Err(io::Error::other("it is too long"));
    }
    Ok(text)
}
