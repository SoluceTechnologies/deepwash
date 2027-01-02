use clap::Args;

use super::ItemChoice;

#[derive(Debug, Default, Clone, Args)]
pub struct OptimizeArgs {
    #[arg(
        long,
        value_name = "TASK,...",
        help = "Select these tasks too. Give the name that stands below each task. Can be repeated"
    )]
    pub select: Vec<String>,
    #[arg(
        long,
        value_name = "TASK,...",
        help = "Never do these tasks. Wins over --select. Can be repeated"
    )]
    pub exclude: Vec<String>,
}

impl OptimizeArgs {
    pub fn read_choice(&self) -> ItemChoice {
        ItemChoice {
            select: self.select.clone(),
            exclude: self.exclude.clone(),
            ..ItemChoice::default()
        }
    }
}
