use clap::Args;

use super::ItemChoice;

#[derive(Debug, Default, Clone, Args)]
#[command(
    after_help = "Only your download folder and your desktop are searched, and one level of folders inside them. A project, a repository and a hidden folder are left alone. An installer is listed when it came at least 14 days ago, and nothing is selected by default: name what you want with --select, or choose in the interface. What goes to the Trash frees its space only when you empty the Trash."
)]
pub struct InstallerArgs {
    #[arg(
        long,
        help = "Remove the selected installers for good instead of moving them to the Trash. On Windows, this is the only way"
    )]
    pub permanent: bool,
    #[command(flatten)]
    pub choice: ItemChoice,
}
