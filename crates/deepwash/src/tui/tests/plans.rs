use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use deepwash_core::model::{
    FileIdentity, Item, Method, Plan, Risk, Selection, Size, State, Target, Tool, Weight,
    WhyNotAvailable, WhyNotTicked,
};

use crate::run::{EngineSummary, Findings};
use crate::tui::message::Scanned;

pub const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);
const HOME: &str = "/home/zoe/Projects";

pub fn tell_opening() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

pub fn build_folder(project: &str, name: &str, kind: &str, size: Size, days: u32) -> Item {
    let path = PathBuf::from(format!("{HOME}/{project}/{name}"));
    Item {
        id: path.to_str().unwrap().into(),
        tool: Tool::Purge,
        group: format!("{HOME}/{project}"),
        label: name.into(),
        details: vec![("Kind".into(), kind.into())],
        reasons_not_ticked: Vec::new(),
        target: Target::Path {
            path,
            root: PathBuf::from(HOME),
            identity: FileIdentity {
                volume: 1,
                file: u128::from(size.known_bytes()),
                created: None,
            },
            method: Method::Delete,
        },
        size,
        risk: Risk::Safe,
        preselected: days >= 7,
        state: State::Available,
        last_used: Some(tell_opening() - ONE_DAY * days),
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

pub fn leave_unticked(mut item: Item, risk: Risk, reason: &str) -> Item {
    item.risk = risk;
    item.preselected = false;
    let weight = match risk {
        Risk::Data => Weight::OnlyCopy,
        Risk::Safe | Risk::Costly => Weight::Lasting,
    };
    item.reasons_not_ticked
        .push(WhyNotTicked::new(reason, weight));
    item
}

pub fn protect(mut item: Item, reason: &str, in_short: &'static str) -> Item {
    item.preselected = false;
    item.state = State::Protected(WhyNotAvailable::new(reason, in_short));
    item
}

pub fn list_folders() -> Vec<Item> {
    let recent = "it changed less than 7 days ago";
    vec![
        build_folder(
            "shop-front",
            "node_modules",
            "npm packages",
            Size::Exact(1_240_000_000),
            41,
        ),
        build_folder(
            "shop-front",
            ".next",
            "Next.js build output",
            Size::Exact(310_000_000),
            41,
        ),
        leave_unticked(
            build_folder(
                "shop-api",
                "target",
                "Rust build output",
                Size::Exact(980_000_000),
                0,
            ),
            Risk::Safe,
            recent,
        ),
        build_folder(
            "old-game",
            "target",
            "Rust build output",
            Size::AtLeast(640_000_000),
            400,
        ),
        protect(
            build_folder(
                "old-game",
                "assets/node_modules",
                "npm packages",
                Size::Exact(52_000_000),
                380,
            ),
            "it is in the keep list",
            "kept",
        ),
        leave_unticked(
            build_folder(
                "data-lab",
                ".venv",
                "Python environment",
                Size::Exact(410_000_000),
                90,
            ),
            Risk::Costly,
            "there is no lock file, so the same versions may not come back",
        ),
        leave_unticked(
            build_folder(
                "data-lab",
                ".terragrunt-cache",
                "Terragrunt cache",
                Size::Exact(12_000_000),
                90,
            ),
            Risk::Data,
            "it may hold a local state",
        ),
    ]
}

pub fn finish(items: Vec<Item>, engines: Vec<EngineSummary>) -> Scanned {
    let plan = Plan {
        items,
        ..Plan::default()
    };
    let selection = Selection::preselected(&plan);
    Scanned::from(Findings {
        plan,
        selection,
        engines,
        ..Findings::default()
    })
}
