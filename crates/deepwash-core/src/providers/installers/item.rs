use std::path::Path;

use super::signature::InstallerKind;
use super::survey::Installer;
use crate::model::{Item, Method, Risk, Size, State, Target, Tool, Weight, WhyNotTicked};
use crate::providers::folder_reasons::identify;
use crate::units::format_date_with_seconds;

pub const HOW_TO_REMOVE_FOR_GOOD: &str =
    "To remove it for good instead, use 'deepwash installer --permanent'";
const KIND: &str = "Kind";
const LENGTH: &str = "Length";
const WRITTEN: &str = "Written";
const MAY_NOT_COME_BACK: &str = "you have to find it again when you need it: this version may no \
    longer be offered, and one that you made yourself does not come back";
const MAY_BE_YOURS: &str =
    "a disk image may be one that you made yourself, or the only copy that you have";
const MAY_BE_THE_PROGRAM: &str =
    "this AppImage can be started as it is, so it may be the program that you use";

pub fn describe(installer: &Installer, method: Method) -> Item {
    let path = &installer.path;
    let (risk, reason) = judge(installer);
    Item {
        id: identify(path),
        tool: Tool::Installer,
        group: identify(path.parent().unwrap_or(path)),
        label: identify(Path::new(path.file_name().unwrap_or_default())),
        details: list_details(installer),
        reasons_not_ticked: vec![reason],
        target: Target::Path {
            path: path.clone(),
            root: installer.root.clone(),
            identity: installer.meta.identity,
            method,
        },
        size: Size::Unknown,
        risk,
        preselected: false,
        state: installer
            .objection
            .as_ref()
            .map_or(State::Available, |objection| {
                State::Skipped(objection.describe())
            }),
        last_used: Some(installer.newest),
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

pub fn choose_method(is_permanent: bool) -> Method {
    if is_permanent {
        Method::Delete
    } else {
        Method::Trash
    }
}

fn judge(installer: &Installer) -> (Risk, WhyNotTicked) {
    if matches!(
        installer.kind,
        InstallerKind::Iso | InstallerKind::DiskImage
    ) {
        return (
            Risk::Data,
            WhyNotTicked::new(MAY_BE_YOURS, Weight::OnlyCopy),
        );
    }
    if installer.can_be_started {
        let reason = WhyNotTicked::new(MAY_BE_THE_PROGRAM, Weight::Lasting);
        return (Risk::Data, reason);
    }
    let reason = WhyNotTicked::new(MAY_NOT_COME_BACK, Weight::Lasting);
    (Risk::Costly, reason)
}

fn list_details(installer: &Installer) -> Vec<(String, String)> {
    let meta = &installer.meta;
    let details = [
        (KIND, installer.kind.name().to_string()),
        (LENGTH, format!("{} bytes", meta.len)),
        (WRITTEN, format_date_with_seconds(meta.modified)),
    ];
    details
        .map(|(name, value)| (name.to_string(), value))
        .into()
}
