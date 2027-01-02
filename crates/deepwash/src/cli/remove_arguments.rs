use clap::Args;

#[derive(Debug, Default, Clone, Copy, Args)]
#[command(
    after_help = "It takes the settings, the last totals, the program and the history, in this order, and nothing else. A program that a package manager installed goes through that manager, or the command to run is shown. What Deepwash did not write stays, also in its own folders."
)]
pub struct RemoveArgs {
    #[arg(long, help = "Leave the settings, for a later installation")]
    pub keep_settings: bool,
}
