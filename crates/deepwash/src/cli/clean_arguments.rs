use clap::{Args, Subcommand};

use super::ItemChoice;

#[derive(Debug, Default, Clone, Args)]
#[command(
    after_help = "A cache of a program that runs is left alone: close the program first. A file that you put into a cache folder yourself goes with it, because nothing tells it from the rest. 'deepwash rules' lists every cache that Deepwash knows. The build output of your projects is the work of 'deepwash purge'. What applications left behind that are gone is listed by 'deepwash uninstall'."
)]
pub struct CleanArgs {
    #[command(flatten)]
    pub choice: ItemChoice,
}

#[derive(Debug, Clone, Subcommand)]
pub enum RulesAction {
    #[command(about = "List the rules of this system. This is what 'deepwash rules' does alone")]
    List,
    #[command(
        about = "Say what one rule offers, on every system, and where that knowledge comes from"
    )]
    Explain {
        #[arg(
            value_name = "ID",
            help = "Identifier of the rule, as 'deepwash rules' lists it"
        )]
        id: String,
    },
}
