use clap::Args;

#[derive(Debug, Default, Clone, Copy, Args)]
#[command(
    after_help = "The settings and the history go only when the program is really gone, because a program that stays needs its keep list. A program that a package manager installed goes through that manager. Where Deepwash cannot do that, as on Windows or with Homebrew, it says what to run and which folders to delete after that. The exit code is then 0 as well: in the JSON document, 'own_removal.program.removed' tells whether the program is gone. What Deepwash did not write stays, also in its own folders."
)]
pub struct RemoveArgs {
    #[arg(long, help = "Leave the settings, for a later installation")]
    pub keep_settings: bool,
}
