use clap::CommandFactory;

use super::Cli;

const COMMANDS_THAT_APPLY: [&str; 7] = [
    "clean",
    "docker",
    "purge",
    "installer",
    "uninstall",
    "optimize",
    "remove",
];
const OPTIONS_TO_APPLY: [&str; 3] = ["apply", "yes", "dry_run"];
const OPTION_ABOUT_THE_JOURNAL: &str = "no_journal";

pub fn can_be_applied(command: &str) -> bool {
    COMMANDS_THAT_APPLY.contains(&command)
}

pub fn writes_the_journal(command: &str) -> bool {
    can_be_applied(command) && command != "remove"
}

pub fn build_command() -> clap::Command {
    let mut whole = Cli::command();
    let names = whole.get_subcommands().map(|command| command.get_name());
    let names: Vec<String> = names.map(Into::into).collect();
    for name in names {
        for option in list_options_without_effect(&name) {
            let hidden = whole.get_arguments().find(|known| known.get_id() == option);
            let hidden = hidden.map(|known| known.clone().hide(true));
            whole = whole.mut_subcommand(&name, |command| command.args(hidden));
        }
    }
    whole
}

fn list_options_without_effect(command: &str) -> Vec<&'static str> {
    let to_apply = OPTIONS_TO_APPLY.into_iter();
    let about_the_journal = [OPTION_ABOUT_THE_JOURNAL].into_iter();
    to_apply
        .filter(|_| !can_be_applied(command))
        .chain(about_the_journal.filter(|_| !writes_the_journal(command)))
        .collect()
}
