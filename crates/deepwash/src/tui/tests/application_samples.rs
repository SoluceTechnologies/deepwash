use std::path::PathBuf;

use deepwash_core::model::{
    Item, Method, OwnerCommand, Risk, Size, State, Target, Tool, WhyNotAvailable,
};
use deepwash_core::providers::uninstall::LEFT_BY_WHAT_IS_GONE;
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::plans::{build_folder, leave_unticked};
use super::recorded::compare;

pub const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];
pub const VIDEO: &str = "application:flatpak-user:org.acme.VideoStudio/x86_64/stable";
pub const OFFICE: &str = "application:apt:office-suite";
pub const VIDEO_CACHE: &str = "/home/zoe/.var/app/org.acme.VideoStudio/cache";
pub const VIDEO_DATA: &str = "/home/zoe/.var/app/org.acme.VideoStudio";

pub fn build_application(name: &str, id: &str, size: u64, facts: &[(&str, &str)]) -> Item {
    let source = id.split(':').nth(1).unwrap();
    let words = facts.iter().find(|(name, _)| *name == "Starts");
    let words = words.map_or("", |(_, words)| words);
    let (last, first): (Vec<_>, Vec<_>) = facts.iter().partition(|(name, _)| *name == "Starts");
    Item {
        id: id.into(),
        tool: Tool::Uninstall,
        group: source.into(),
        label: name.into(),
        details: first
            .into_iter()
            .chain(last)
            .map(|(name, value)| ((*name).into(), (*value).into()))
            .collect(),
        target: Target::Owner {
            command: OwnerCommand::AptRemove,
            command_line: words.split(' ').map(str::to_string).collect(),
            passed_on: Vec::new(),
            extra: vec![id.into()],
            place: None,
            also_changes: Vec::new(),
            shown: None,
        },
        risk: Risk::Costly,
        preselected: false,
        last_used: None,
        ..build_folder("", "", "", Size::Estimated(size), 0)
    }
}

pub fn refuse(item: Item, reason: &str, in_short: &'static str) -> Item {
    Item {
        state: State::Skipped(WhyNotAvailable::new(reason, in_short)),
        ..item
    }
}

pub fn leave_behind(owner: &Item, kind: &str, place: &str, size: u64, days: u32) -> Item {
    let mut item = build_folder("", "", "", Size::Exact(size), days);
    if let Target::Path { path, method, .. } = &mut item.target {
        *path = PathBuf::from(place);
        *method = Method::Trash;
    }
    Item {
        id: place.into(),
        tool: Tool::Uninstall,
        group: owner.group.clone(),
        label: format!("{kind} of {}", owner.label),
        details: vec![
            ("Path".into(), place.into()),
            ("Holds".into(), format!("its {}", kind.to_lowercase())),
            (
                "Tied by".into(),
                "its identifier, org.acme.VideoStudio".into(),
            ),
        ],
        risk: Risk::Costly,
        preselected: false,
        blocked_by: vec![owner.id.clone()],
        ..item
    }
}

pub fn list_applications() -> Vec<Item> {
    let video = build_application(
        "Video Studio",
        VIDEO,
        1_900_000_000,
        &[
            ("Package", "org.acme.VideoStudio/x86_64/stable"),
            ("What goes", "org.acme.VideoStudio/x86_64/stable"),
            (
                "Starts",
                "/usr/bin/flatpak uninstall --noninteractive --no-related --user app/org.acme.VideoStudio/x86_64/stable",
            ),
            (
                "May go too",
                "a runtime that is out of support, when nothing needs it any more",
            ),
        ],
    );
    let cache = format!("{VIDEO_DATA}/cache");
    let cache = leave_behind(&video, "Cache", &cache, 210_000_000, 2);
    let data = leave_behind(&video, "Data", VIDEO_DATA, 3_400_000_000, 2);
    let data = leave_unticked(
        data,
        Risk::Data,
        "it may hold files that exist nowhere else",
    );
    let office = build_application(
        "Office Suite",
        OFFICE,
        720_000_000,
        &[
            ("Package", "office-suite"),
            ("Version", "7.2"),
            (
                "What goes",
                "office-suite 7.2, office-draw 7.2, office-help-en 7.2, office-writer 7.2",
            ),
            (
                "Starts",
                "sudo -H /usr/bin/apt-get --assume-yes --no-download --option=Dir::Etc::SourceList=/dev/null --option=Dir::Etc::SourceParts=/dev/null --option=Dir::Cache::pkgcache= --option=Dir::Cache::srcpkgcache= --option=DPkg::Lock::Timeout=0 --option=APT::Solver=internal --option=APT::Planner=internal --option=APT::Get::AutomaticRemove=false --option=APT::Get::Purge=false --option=APT::Get::allow-remove-essential=false --option=APT::Get::allow-change-held-packages=false --option=APT::Get::allow-downgrades=false --option=APT::Cmd::Pattern-Only=true remove -- office-suite:native",
            ),
            (
                "What stays",
                "its settings in /etc, its files in your home folder, and the packages that only it needed",
            ),
            ("Rights", "administrator"),
        ],
    );
    let mut office = leave_unticked(office, Risk::Costly, "it also uninstalls 'Office Draw'");
    office.risk = Risk::Data;
    let photo = build_application(
        "Photo Desk",
        "application:snap:photo-desk",
        640_000_000,
        &[
            ("Package", "photo-desk"),
            ("Starts", "sudo -H /usr/bin/snap remove photo-desk"),
            (
                "Goes too",
                "/home/zoe/snap/photo-desk, of which snap keeps a copy for about 30 days",
            ),
        ],
    );
    let photo = leave_unticked(
        photo,
        Risk::Data,
        "snap also deletes its data, for every account of this computer",
    );
    let notes = build_application(
        "Notes",
        "application:apt:notes",
        48_000_000,
        &[
            ("Package", "notes"),
            (
                "Starts",
                "sudo -H /usr/bin/apt-get --assume-yes --no-download --option=Dir::Etc::SourceList=/dev/null --option=Dir::Etc::SourceParts=/dev/null --option=Dir::Cache::pkgcache= --option=Dir::Cache::srcpkgcache= --option=DPkg::Lock::Timeout=0 --option=APT::Solver=internal --option=APT::Planner=internal --option=APT::Get::AutomaticRemove=false --option=APT::Get::Purge=false --option=APT::Get::allow-remove-essential=false --option=APT::Get::allow-change-held-packages=false --option=APT::Get::allow-downgrades=false --option=APT::Cmd::Pattern-Only=true remove -- notes:native",
            ),
        ],
    );
    let files = build_application(
        "Files",
        "application:apt:files",
        9_000_000,
        &[("Package", "files")],
    );
    let files = refuse(files, "the desktop needs it", "needed by the system");
    let chat = build_application(
        "Chat",
        "application:snap:chat",
        310_000_000,
        &[("Package", "chat")],
    );
    let chat = refuse(
        chat,
        "chat is running. Close it first, then try again",
        "running",
    );
    let place = "/home/zoe/.var/app/org.acme.OldPaint";
    let gone = leave_behind(&video, "Data", place, 86_000_000, 210);
    let gone = Item {
        group: LEFT_BY_WHAT_IS_GONE.into(),
        label: "org.acme.OldPaint".into(),
        details: vec![
            ("Identifier".into(), "org.acme.OldPaint".into()),
            ("Path".into(), place.into()),
        ],
        blocked_by: Vec::new(),
        ..leave_unticked(
            gone,
            Risk::Data,
            "no application in the list has this identifier, but a command line tool, or an application on another disk, may still use it",
        )
    };
    vec![video, cache, data, office, photo, notes, chat, files, gone]
}

pub fn see_applications() -> Person {
    Person::see(Tool::Uninstall, list_applications())
}

pub fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

pub fn select(person: &mut Person, ids: &[&str]) {
    for id in ids {
        person.press(KeyCode::Home);
        while person.name_item_at_cursor() != *id {
            person.press(KeyCode::Down);
        }
        person.type_key(' ');
    }
}

pub fn choose_some() -> Person {
    let mut person = see_applications();
    select(&mut person, &[VIDEO, VIDEO_CACHE, VIDEO_DATA, OFFICE]);
    person.press(KeyCode::Enter);
    person
}

pub fn list_shown(person: &Person) -> Vec<&str> {
    let list = person.list();
    let positions = list.view.iterate_positions();
    positions
        .map(|position| list.findings.plan.items[position].label.as_str())
        .collect()
}
