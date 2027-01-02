use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::TouchIdError;
use super::policy::holds_own_line;
use super::words::{asks_touch_id, find_line_that_is_not_understood, includes, mentions_touch_id};
use crate::exec::OwnerTools;
use crate::platform::{Kind, metadata, open_ordinary_file};

const FOLDER: &str = "etc/pam.d";
const SUDO_POLICY: &str = "sudo";
const TEMPLATE: &str = "sudo_local.template";
const LOCAL_POLICY: &str = "sudo_local";
const PREPARED_POLICY: &str = "sudo_local.deepwash";
const MOST_BYTES: u64 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchId {
    Off,
    On,
    OnByHand,
    OnInSudoItself,
}

pub(super) struct Policies {
    pub state: TouchId,
    pub asked_in: PathBuf,
    pub local: PathBuf,
    pub prepared: PathBuf,
    pub contents: Option<String>,
}

pub fn read_touch_id(tools: &OwnerTools) -> Result<TouchId, TouchIdError> {
    Policies::read(tools).map(|policies| policies.state)
}

impl Policies {
    pub fn read(tools: &OwnerTools) -> Result<Self, TouchIdError> {
        if !tools.is_on_a_mac() {
            return Err(TouchIdError::OtherSystem);
        }
        let folder = tools.root().join(FOLDER);
        let (sudo, template) = (folder.join(SUDO_POLICY), folder.join(TEMPLATE));
        let of_sudo = read_policy(&sudo, tools)?.unwrap_or_default();
        let offered = read_policy(&template, tools)?.unwrap_or_default();
        if !includes(&of_sudo, LOCAL_POLICY) || !mentions_touch_id(&offered) {
            return Err(TouchIdError::NotOffered { sudo, template });
        }
        let local = folder.join(LOCAL_POLICY);
        let contents = read_policy(&local, tools)?;
        let text = contents.as_deref().unwrap_or_default();
        let (state, asked_in) = if holds_own_line(text) {
            (TouchId::On, &local)
        } else if asks_touch_id(text) {
            (TouchId::OnByHand, &local)
        } else if asks_touch_id(&of_sudo) {
            (TouchId::OnInSudoItself, &sudo)
        } else {
            (TouchId::Off, &local)
        };
        Ok(Self {
            state,
            asked_in: asked_in.clone(),
            prepared: folder.join(PREPARED_POLICY),
            contents,
            local,
        })
    }
}

pub(super) fn read_policy(file: &Path, tools: &OwnerTools) -> Result<Option<String>, TouchIdError> {
    let refuse = |problem: String| TouchIdError::Unusable {
        file: file.to_path_buf(),
        problem,
    };
    let found = match metadata(file) {
        Ok(found) => Some(found),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(refuse(format!("cannot be read ({error})"))),
    };
    let kind = found.map(|found| found.kind);
    if kind.is_some_and(|kind| kind != Kind::File) {
        return Err(refuse("is a link, a folder or a device".into()));
    }
    let trusted = kind.map_or_else(|| file.parent(), |_| Some(file));
    if !trusted.is_some_and(|place| tools.is_changed_only_by_the_administrator(place)) {
        return Err(refuse(
            "can be changed by another account than the one of the administrator, or is not there"
                .into(),
        ));
    }
    if kind.is_none() {
        return Ok(None);
    }
    let text = read_text(file).map_err(|error| refuse(format!("cannot be read ({error})")))?;
    match find_line_that_is_not_understood(&text) {
        Some(line) => Err(refuse(format!(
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
