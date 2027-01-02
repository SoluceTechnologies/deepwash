use std::path::PathBuf;

use clap::{Args, value_parser};

const USUAL_DEPTH: u8 = 1;
const GREATEST_DEPTH: i64 = 20;

#[derive(Debug, Default, Clone, Args)]
#[command(
    after_help = "In the interface, on Linux and macOS, what you select can be moved to the Trash, after a review and a question, and nothing is removed for good. As text or JSON, it only looks. Another disk or a network folder below PATH is named and not searched. Give its path to analyse it."
)]
pub struct AnalyzeArgs {
    #[arg(help = "Folder to analyse [default: your home folder]")]
    pub path: Option<PathBuf>,
    #[arg(
        long,
        value_name = "LEVELS",
        value_parser = value_parser!(u8).range(1..=GREATEST_DEPTH),
        help = "Levels of folders to list as text or JSON, from 1 to 20 [default: 1]. In a terminal, it prints text instead of opening the interface"
    )]
    pub depth: Option<u8>,
}

impl AnalyzeArgs {
    pub fn choose_depth(&self) -> u8 {
        self.depth.unwrap_or(USUAL_DEPTH)
    }
}
