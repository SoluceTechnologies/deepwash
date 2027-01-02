use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::model::{ScanEvent, Ticks, Tool};
use deepwash_core::providers::analyze::Marked;
use ratatui::crossterm::event::{KeyEvent, MouseEvent};

use super::explorer::{ExplorerNews, ExplorerTask};
use super::history::ReadHistory;
use super::overview::DiskNews;
use crate::commands::Sample;
use crate::exit::Failure;
use crate::run::{Findings, Reclaimable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Overview,
    Clean,
    Docker,
    Purge,
    Installer,
    Uninstall,
    Analyze,
    Status,
    Optimize,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    List,
    Review,
    Confirm,
    Progress,
    Result,
}

#[derive(Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "a message is moved once through a channel, boxing it would buy nothing"
)]
pub enum Message {
    Key(KeyEvent, Duration),
    Mouse(MouseEvent),
    Paste(String),
    Resize(u16, u16),
    Interrupt,
    Scan(Tool, ScanEvent),
    ScanWaits(Tool, String),
    ScanDone(Tool, Result<Scanned, Failure>),
    DiskRead(DiskNews),
    HistoryRead(Result<ReadHistory, String>),
    Kept(PathBuf, Result<PathBuf, String>),
    Explorer(ExplorerNews),
    Sampled(Sample),
    Apply(ApplyEvent),
    Applied(Result<Report, NotStarted>),
    Tick(Duration),
    Drawn(Duration),
}

#[derive(Debug)]
pub enum Effect {
    StartScan(Tool),
    ReadDisk,
    ReadHistory,
    Forget(ReadHistory),
    Explore(ExplorerTask),
    StartWatching,
    StopWatching,
    Apply(Approved),
    CancelApply,
    LeaveAtOnce,
    Keep(PathBuf),
    Quit,
}

#[derive(Debug, Default)]
pub struct Scanned {
    pub findings: Findings,
    pub ticks: Ticks,
    pub could_be_freed: Reclaimable,
}

impl From<Findings> for Scanned {
    fn from(findings: Findings) -> Self {
        let ticks = Ticks::read(&findings.plan, &findings.selection);
        Self {
            could_be_freed: Reclaimable::read(&findings, &ticks),
            findings,
            ticks,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Approved {
    pub tool: Tool,
    pub findings: Arc<Findings>,
    pub marked: Arc<[Marked]>,
    pub goes_on_without_journal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotStarted {
    WouldNotBeWrittenDown(String),
    Refused(Failure),
}

impl From<Failure> for NotStarted {
    fn from(failure: Failure) -> Self {
        Self::Refused(failure)
    }
}

const NUMBER_KEYS: usize = 10;

impl Screen {
    pub const ALL: [Self; 10] = [
        Self::Overview,
        Self::Clean,
        Self::Docker,
        Self::Purge,
        Self::Installer,
        Self::Uninstall,
        Self::Analyze,
        Self::Status,
        Self::Optimize,
        Self::History,
    ];

    pub fn find_number(self) -> Option<usize> {
        let place = Self::ALL.iter().position(|screen| *screen == self);
        place.map(Self::number_at)
    }

    pub fn number_at(place: usize) -> usize {
        (place + 1) % NUMBER_KEYS
    }

    pub fn find_by_digit(digit: char) -> Option<Self> {
        let number = usize::try_from(digit.to_digit(10)?).ok()?;
        let mut screens = Self::ALL.into_iter();
        screens.find(|screen| screen.find_number() == Some(number))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Clean => "Clean",
            Self::Docker => "Docker",
            Self::Purge => "Purge",
            Self::Installer => "Installer",
            Self::Uninstall => "Uninstall",
            Self::Optimize => "Optimize",
            Self::Analyze => "Analyze",
            Self::Status => "Status",
            Self::History => "History",
        }
    }

    pub fn of(tool: Tool) -> Option<Self> {
        match tool {
            Tool::Clean => Some(Self::Clean),
            Tool::Docker => Some(Self::Docker),
            Tool::Purge => Some(Self::Purge),
            Tool::Installer => Some(Self::Installer),
            Tool::Uninstall => Some(Self::Uninstall),
            Tool::Optimize => Some(Self::Optimize),
            Tool::Analyze => None,
        }
    }

    pub fn find_tool(self) -> Option<Tool> {
        match self {
            Self::Clean => Some(Tool::Clean),
            Self::Docker => Some(Tool::Docker),
            Self::Purge => Some(Tool::Purge),
            Self::Installer => Some(Tool::Installer),
            Self::Uninstall => Some(Tool::Uninstall),
            Self::Optimize => Some(Tool::Optimize),
            Self::Overview | Self::Analyze | Self::Status | Self::History => None,
        }
    }
}
