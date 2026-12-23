use std::path::PathBuf;

const DEFAULT_AGE_IN_DAYS: u32 = 7;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    #[default]
    Auto,
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub keep: Vec<PathBuf>,
    pub purge_paths: Vec<PathBuf>,
    pub recent_days: u32,
    pub stopped_days: u32,
    pub cache_days: u32,
    pub threads: Option<usize>,
    pub theme: ThemeChoice,
    pub reduced_motion: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            keep: Vec::new(),
            purge_paths: Vec::new(),
            recent_days: DEFAULT_AGE_IN_DAYS,
            stopped_days: DEFAULT_AGE_IN_DAYS,
            cache_days: DEFAULT_AGE_IN_DAYS,
            threads: None,
            theme: ThemeChoice::default(),
            reduced_motion: false,
        }
    }
}
