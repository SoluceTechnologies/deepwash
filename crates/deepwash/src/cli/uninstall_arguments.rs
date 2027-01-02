use clap::Args;

use super::ItemChoice;

#[derive(Debug, Default, Clone, Args)]
#[command(
    after_help = "Nothing is selected by default: name what you want to uninstall, or choose in the interface. The package manager or the uninstaller that belongs to an application removes it, and the list says first what goes with it. What an application leaves behind, such as its settings and its data, is listed below it. It stays unless you name it with --select too, and then it goes to the Trash. A snap and an application of the Microsoft Store are different: snap and Windows delete their data with them, whatever you choose, and the list says so."
)]
pub struct UninstallArgs {
    #[arg(
        value_name = "NAME",
        help = "Application to uninstall: its name, the name of its package, or its identifier. The list then shows only what is named"
    )]
    pub names: Vec<String>,
    #[arg(
        long,
        value_name = "ID,...",
        help = "Select these too. Give the name or the identifier of an application, or the full path of what it leaves behind. Can be repeated"
    )]
    pub select: Vec<String>,
    #[arg(
        long,
        value_name = "ID,...",
        help = "Never remove these. Wins over the names and --select. Can be repeated"
    )]
    pub exclude: Vec<String>,
}

impl UninstallArgs {
    pub fn read_choice(&self) -> ItemChoice {
        ItemChoice {
            select: self.select.clone(),
            exclude: self.exclude.clone(),
            only: self.names.clone(),
            ..ItemChoice::default()
        }
    }
}
