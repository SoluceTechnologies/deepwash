//! The plan a scan produces, and what is ticked in it.

use std::collections::HashSet;
use std::ops::Add;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use crate::sanitize::clean_text;

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Docker,
    Purge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Risk {
    /// Rebuilt automatically, cheaply.
    Safe,
    /// Rebuilt, but with a large download or no certainty of the same version.
    Costly,
    /// May hold something unique.
    Data,
}

/// Allocated bytes, with how certain the number is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Exact(u64),
    /// Partial scan.
    AtLeast(u64),
    /// Reported by a tool.
    Estimated(u64),
    Unknown,
}

/// The sum is only as certain as its weakest part.
impl Add for Size {
    type Output = Size;

    fn add(self, other: Size) -> Size {
        use Size::*;
        match (self, other) {
            (Exact(a), Exact(b)) => Exact(a.saturating_add(b)),
            (Exact(a) | Estimated(a), Estimated(b)) | (Estimated(a), Exact(b)) => {
                Estimated(a.saturating_add(b))
            }
            (AtLeast(a), Exact(b) | AtLeast(b) | Estimated(b))
            | (Exact(b) | Estimated(b), AtLeast(a)) => AtLeast(a.saturating_add(b)),
            (Unknown, Unknown) => Unknown,
            (Unknown, Exact(a) | AtLeast(a) | Estimated(a))
            | (Exact(a) | AtLeast(a) | Estimated(a), Unknown) => AtLeast(a),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Delete,
    EmptyContents,
    Trash,
}

/// Tells whether a path still is what was scanned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileIdentity {
    pub volume: u64,
    pub file: u128,
    pub created: Option<SystemTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockerKind {
    Container,
    Image,
    Network,
    Volume,
    BuildCache,
    BuildRecords,
}

/// What removing an item acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Path {
        path: PathBuf,
        root: PathBuf,
        identity: FileIdentity,
        method: Method,
    },
    Docker {
        engine: String,
        kind: DockerKind,
        id: String,
        refs: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Available,
    Protected(String),
    Skipped(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub tool: Tool,
    pub group: String,
    pub label: String,
    pub details: Vec<(String, String)>,
    pub target: Target,
    pub size: Size,
    pub risk: Risk,
    pub preselected: bool,
    pub state: State,
    pub last_used: Option<SystemTime>,
    /// Ids that must be ticked first.
    pub blocked_by: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub items: Vec<Item>,
    pub notes: Vec<String>,
}

/// The ticked items. A ticked item is always available, and everything in its
/// `blocked_by` is ticked too.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    ids: HashSet<String>,
}

impl Selection {
    pub fn preselected(plan: &Plan) -> Self {
        let wanted = plan
            .items
            .iter()
            .filter(|item| item.preselected && item.risk != Risk::Data)
            .map(|item| item.id.as_str());
        Self {
            ids: tickable(plan, &wanted.collect()),
        }
    }

    /// Ticks or unticks an item and returns whether it is now ticked.
    /// Unticking also unticks what it was blocking.
    pub fn toggle(&mut self, plan: &Plan, id: &str) -> Result<bool, String> {
        let item = find(plan, id)?;
        let mut wanted = self.wanted();
        let tick = !wanted.remove(id);
        if tick {
            wanted.insert(id);
        }
        let ids = tickable(plan, &wanted);
        if tick && !ids.contains(id) {
            return Err(refusal(plan, item, &ids));
        }
        self.ids = ids;
        Ok(tick)
    }

    /// Ticks everything that can be, except `Data` items.
    pub fn select_all(&mut self, plan: &Plan) {
        let mut wanted = self.wanted();
        wanted.extend(
            plan.items
                .iter()
                .filter(|item| item.risk != Risk::Data)
                .map(|item| item.id.as_str()),
        );
        self.ids = tickable(plan, &wanted);
    }

    pub fn clear(&mut self) {
        self.ids.clear();
    }

    /// Ticks `select`, then unticks `exclude`. On error nothing changes.
    pub fn apply_flags(
        &mut self,
        plan: &Plan,
        select: &[String],
        exclude: &[String],
    ) -> Result<(), String> {
        for id in select.iter().chain(exclude) {
            find(plan, id)?;
        }
        let mut wanted = self.wanted();
        wanted.extend(select.iter().map(String::as_str));
        for id in exclude {
            wanted.remove(id.as_str());
        }
        let ids = tickable(plan, &wanted);
        // What was asked for by name is never dropped silently.
        for id in select.iter().filter(|id| !exclude.contains(id)) {
            if !ids.contains(id) {
                return Err(refusal(plan, find(plan, id)?, &ids));
            }
        }
        self.ids = ids;
        Ok(())
    }

    pub fn contains(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    fn wanted(&self) -> HashSet<&str> {
        self.ids.iter().map(String::as_str).collect()
    }

    fn ticked<'a>(&self, plan: &'a Plan) -> impl Iterator<Item = &'a Item> {
        plan.items.iter().filter(|item| self.contains(&item.id))
    }

    pub fn total(&self, plan: &Plan) -> Size {
        self.ticked(plan)
            .map(|item| item.size)
            .reduce(Size::add)
            .unwrap_or(Size::Exact(0))
    }

    pub fn has_data(&self, plan: &Plan) -> bool {
        self.ticked(plan).any(|item| item.risk == Risk::Data)
    }
}

/// The part of `wanted` that may be ticked together. Built up from nothing,
/// so a cycle or a missing blocker is never ticked.
// ponytail: one pass per link of a chain listed backwards; chains are a few
// items long. Order the items by blocker first if that changes.
fn tickable(plan: &Plan, wanted: &HashSet<&str>) -> HashSet<String> {
    let mut ids = HashSet::new();
    loop {
        let before = ids.len();
        for item in &plan.items {
            if item.state == State::Available
                && wanted.contains(item.id.as_str())
                && item.blocked_by.iter().all(|id| ids.contains(id))
            {
                ids.insert(item.id.clone());
            }
        }
        if ids.len() == before {
            return ids;
        }
    }
}

fn find<'a>(plan: &'a Plan, id: &str) -> Result<&'a Item, String> {
    plan.items
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(|| format!("no item with id {}", clean_text(id.as_ref())))
}

/// Why `item` is not among the ticked `ids`.
fn refusal(plan: &Plan, item: &Item, ids: &HashSet<String>) -> String {
    let label = clean_text(item.label.as_ref());
    if let State::Protected(reason) | State::Skipped(reason) = &item.state {
        let reason = clean_text(reason.as_ref());
        return format!("{label} cannot be selected: {reason}");
    }
    let blockers: Vec<String> = item
        .blocked_by
        .iter()
        .filter(|id| !ids.contains(*id))
        .map(|id| {
            let name = find(plan, id).map_or(id, |blocker| &blocker.label);
            clean_text(name.as_ref())
        })
        .collect();
    format!("{label} cannot be selected before {}", blockers.join(", "))
}

/// Shared flag that asks long operations to stop.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
// Items are moved once through a channel; boxing them would buy nothing.
#[allow(clippy::large_enum_variant)]
pub enum ScanEvent {
    Item(Item),
    Sized {
        id: String,
        size: Size,
        last_used: Option<SystemTime>,
        preselected: bool,
    },
    Progress {
        entries: u64,
    },
    Note(String),
}

/// Why a provider could not finish.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("{reason}. {next_step}")]
    Unavailable { reason: String, next_step: String },
    #[error("{0}")]
    Refused(String),
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Other(String),
}

pub trait Provider {
    fn tool(&self) -> Tool;
    fn scan(&self, cancel: &CancelToken, out: &Sender<ScanEvent>) -> Result<(), ProviderError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use Size::*;

    fn item(id: &str) -> Item {
        Item {
            id: id.into(),
            tool: Tool::Docker,
            group: "group".into(),
            label: format!("label-{id}"),
            details: Vec::new(),
            target: Target::Docker {
                engine: "engine".into(),
                kind: DockerKind::Image,
                id: id.into(),
                refs: Vec::new(),
            },
            size: Exact(1),
            risk: Risk::Safe,
            preselected: false,
            state: State::Available,
            last_used: None,
            blocked_by: Vec::new(),
        }
    }

    fn ticked(id: &str) -> Item {
        Item {
            preselected: true,
            ..item(id)
        }
    }

    fn blocked(id: &str, by: &str) -> Item {
        Item {
            blocked_by: vec![by.into()],
            ..item(id)
        }
    }

    fn plan(items: impl IntoIterator<Item = Item>) -> Plan {
        Plan {
            items: items.into_iter().collect(),
            notes: Vec::new(),
        }
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn ticked_ids(selection: &Selection) -> Vec<&str> {
        let mut found: Vec<&str> = selection.ids.iter().map(String::as_str).collect();
        found.sort_unstable();
        found
    }

    /// `c` is blocked by `b`, itself blocked by `a`; listed backwards.
    fn chain() -> Plan {
        plan([blocked("c", "b"), blocked("b", "a"), item("a")])
    }

    /// A cycle, a missing blocker, and an item behind the cycle.
    fn stuck() -> Plan {
        plan([
            blocked("x", "y"),
            blocked("y", "x"),
            blocked("self", "self"),
            blocked("orphan", "gone"),
            blocked("behind", "x"),
        ])
    }

    #[test]
    fn sizes_add_to_weakest_certainty() {
        for (a, b, sum) in [
            (Exact(1), Exact(2), Exact(3)),
            (Exact(1), AtLeast(2), AtLeast(3)),
            (Exact(1), Estimated(2), Estimated(3)),
            (Estimated(1), Estimated(2), Estimated(3)),
            (AtLeast(1), Estimated(2), AtLeast(3)),
            (AtLeast(1), AtLeast(2), AtLeast(3)),
            (Exact(5), Unknown, AtLeast(5)),
            (AtLeast(5), Unknown, AtLeast(5)),
            (Estimated(5), Unknown, AtLeast(5)),
            (Unknown, Unknown, Unknown),
            (Exact(u64::MAX), Exact(1), Exact(u64::MAX)),
        ] {
            assert_eq!(a + b, sum, "{a:?} + {b:?}");
            assert_eq!(b + a, sum, "{b:?} + {a:?}");
        }
    }

    #[test]
    fn preselected_skips_data_unavailable_and_blocked_items() {
        let plan = plan([
            Item {
                blocked_by: ids(&["a"]),
                ..ticked("b")
            },
            ticked("a"),
            Item {
                risk: Risk::Data,
                ..ticked("data")
            },
            Item {
                state: State::Skipped("in use".into()),
                ..ticked("busy")
            },
            Item {
                blocked_by: ids(&["data"]),
                ..ticked("behind-data")
            },
            item("plain"),
        ]);
        assert_eq!(ticked_ids(&Selection::preselected(&plan)), ["a", "b"]);
        assert_eq!(Selection::preselected(&stuck()), Selection::default());
    }

    #[test]
    fn data_is_never_ticked_in_bulk() {
        let plan = plan([
            item("a"),
            Item {
                risk: Risk::Data,
                ..item("data")
            },
            blocked("behind-data", "data"),
            Item {
                state: State::Protected("system".into()),
                ..item("kept")
            },
        ]);
        let mut selection = Selection::default();
        selection.select_all(&plan);
        assert_eq!(ticked_ids(&selection), ["a"]);
        assert!(!selection.has_data(&plan));

        // Ticked by hand, it stays and unblocks the rest.
        selection.toggle(&plan, "data").unwrap();
        selection.select_all(&plan);
        assert_eq!(ticked_ids(&selection), ["a", "behind-data", "data"]);
        assert!(selection.has_data(&plan));

        selection.clear();
        assert_eq!(selection, Selection::default());
    }

    #[test]
    fn select_all_handles_chains_and_cycles() {
        let mut selection = Selection::default();
        selection.select_all(&chain());
        assert_eq!(ticked_ids(&selection), ["a", "b", "c"]);

        let mut selection = Selection::default();
        selection.select_all(&stuck());
        assert_eq!(selection, Selection::default());
    }

    #[test]
    fn blocked_item_cannot_be_ticked_before_its_blockers() {
        let plan = chain();
        let mut selection = Selection::default();
        let error = selection.toggle(&plan, "b").unwrap_err();
        assert_eq!(error, "label-b cannot be selected before label-a");
        assert!(!selection.contains("b"));
        assert_eq!(selection.toggle(&plan, "a"), Ok(true));
        assert_eq!(selection.toggle(&plan, "b"), Ok(true));

        let stuck = stuck();
        for item in &stuck.items {
            assert!(selection.toggle(&stuck, &item.id).is_err(), "{}", item.id);
        }
    }

    #[test]
    fn unticking_a_blocker_unticks_the_blocked_item() {
        let plan = chain();
        let mut selection = Selection::default();
        selection.select_all(&plan);
        assert_eq!(selection.toggle(&plan, "a"), Ok(false));
        assert_eq!(selection, Selection::default());
    }

    #[test]
    fn toggle_explains_why_it_refuses() {
        let plan = plan([Item {
            label: "bad\x1bname".into(),
            state: State::Protected("it is\na system folder".into()),
            ..item("kept")
        }]);
        let mut selection = Selection::default();
        assert_eq!(
            selection.toggle(&plan, "kept").unwrap_err(),
            "bad\u{FFFD}name cannot be selected: it is\u{FFFD}a system folder"
        );
        assert_eq!(
            selection.toggle(&plan, "no\x1bpe").unwrap_err(),
            "no item with id no\u{FFFD}pe"
        );
    }

    #[test]
    fn unknown_id_in_select_flag_is_an_error() {
        let plan = plan([item("a"), ticked("p")]);
        let mut selection = Selection::preselected(&plan);
        let before = selection.clone();
        for (select, exclude) in [(&["a", "nope"][..], &[][..]), (&["a"], &["nope"])] {
            let error = selection
                .apply_flags(&plan, &ids(select), &ids(exclude))
                .unwrap_err();
            assert_eq!(error, "no item with id nope");
            assert_eq!(selection, before);
        }
    }

    #[test]
    fn protected_item_cannot_be_selected_by_flag() {
        let plan = plan([
            item("a"),
            Item {
                state: State::Protected("system".into()),
                ..item("kept")
            },
        ]);
        let mut selection = Selection::default();
        let error = selection
            .apply_flags(&plan, &ids(&["a", "kept"]), &[])
            .unwrap_err();
        assert_eq!(error, "label-kept cannot be selected: system");
        assert_eq!(selection, Selection::default());
    }

    #[test]
    fn select_flags_work_in_any_order() {
        for select in [["a", "b", "c"], ["c", "b", "a"], ["b", "c", "a"]] {
            let mut selection = Selection::default();
            selection.apply_flags(&chain(), &ids(&select), &[]).unwrap();
            assert_eq!(ticked_ids(&selection), ["a", "b", "c"]);
        }
    }

    #[test]
    fn select_flag_without_its_blocker_is_an_error() {
        let mut selection = Selection::default();
        for (select, exclude) in [(&["b"][..], &[][..]), (&["a", "b"], &["a"])] {
            let error = selection
                .apply_flags(&chain(), &ids(select), &ids(exclude))
                .unwrap_err();
            assert_eq!(error, "label-b cannot be selected before label-a");
            assert_eq!(selection, Selection::default());
        }
        assert!(
            selection
                .apply_flags(&stuck(), &ids(&["x", "y"]), &[])
                .is_err()
        );
        assert_eq!(selection, Selection::default());
    }

    #[test]
    fn exclude_wins_and_cascades() {
        let plan = plan([
            ticked("a"),
            Item {
                blocked_by: ids(&["a"]),
                ..ticked("b")
            },
            Item {
                state: State::Protected("system".into()),
                ..item("kept")
            },
        ]);
        let mut selection = Selection::preselected(&plan);
        selection
            .apply_flags(&plan, &ids(&["kept"]), &ids(&["kept", "a"]))
            .unwrap();
        assert_eq!(selection, Selection::default());
    }

    #[test]
    fn total_sums_ticked_items() {
        let plan = plan([
            Item {
                size: Unknown,
                ..item("u")
            },
            Item {
                size: Unknown,
                ..item("v")
            },
            Item {
                size: Exact(5),
                ..item("e")
            },
        ]);
        let mut selection = Selection::default();
        assert_eq!(selection.total(&plan), Exact(0));
        selection.toggle(&plan, "u").unwrap();
        selection.toggle(&plan, "v").unwrap();
        assert_eq!(selection.total(&plan), Unknown);
        selection.toggle(&plan, "e").unwrap();
        assert_eq!(selection.total(&plan), AtLeast(5));
    }

    #[test]
    fn cancel_is_seen_by_clones_on_other_threads() {
        let token = CancelToken::new();
        let clone = token.clone();
        assert!(!token.is_cancelled());
        std::thread::spawn(move || clone.cancel()).join().unwrap();
        assert!(token.is_cancelled());
    }
}
