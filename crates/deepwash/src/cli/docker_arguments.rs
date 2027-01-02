use clap::Args;

use super::ItemChoice;

#[derive(Debug, Default, Clone, Args)]
#[command(
    mut_arg("select", |option| option.help(
        "Select these items too. Give the identifier that the list shows below each item. Can be repeated",
    )),
    mut_arg("exclude", |option| option.help(
        "Never remove these items. What they use stays too. Wins over --select and --all. Can be repeated",
    )),
    mut_arg("min_size", |option| option.help(
        "Leave out items smaller than this, such as 500M or 1G, and those whose size is not known",
    )),
    mut_arg("older_than", |option| option.help(
        "Leave out items used more recently than this. It hides every image, volume and network, because an engine does not say when they were last used",
    ))
)]
pub struct DockerArgs {
    #[arg(
        long,
        value_name = "NAME",
        help = "Use the engine of this Docker context, even on another computer [default: every engine of this computer]"
    )]
    pub context: Option<String>,
    #[arg(
        long,
        value_name = "ADDRESS",
        help = "Use the engine at this address, even on another computer, such as unix:///full/path or ssh://user@server"
    )]
    pub host: Option<String>,
    #[arg(
        long,
        help = "Select everything that one engine holds, running containers and volumes included. Before removing, asks for the name of the engine"
    )]
    pub all: bool,
    #[arg(
        long,
        value_name = "NAME",
        help = "Name of the engine that --all --apply empties, where no terminal can ask for it"
    )]
    pub confirm: Option<String>,
    #[arg(
        long,
        value_name = "DAYS",
        help = "Select containers stopped for this long [default: 'stopped_days' of the settings, or 7]"
    )]
    pub stopped_older_than: Option<u32>,
    #[arg(
        long,
        value_name = "DAYS",
        help = "Select build cache unused for this long [default: 'cache_days' of the settings, or 7]"
    )]
    pub cache_older_than: Option<u32>,
    #[command(flatten)]
    pub choice: ItemChoice,
}

impl DockerArgs {
    pub fn find_conflict(&self, applies: bool) -> Option<String> {
        if self.confirm.is_some() && !(self.all && applies) {
            return Some("--confirm only works with --all --apply. Add both to empty an engine, or leave --confirm out".into());
        }
        let option = self.find_option_that_all_ignores()?;
        Some(format!(
            "--all takes everything that the engine holds, so {option} has no clear meaning beside it. Leave out one of the two, or keep items with --exclude"
        ))
    }

    fn find_option_that_all_ignores(&self) -> Option<&'static str> {
        if !self.all {
            return None;
        }
        let options = [
            (!self.choice.select.is_empty(), "--select"),
            (self.choice.min_size.is_some(), "--min-size"),
            (self.choice.older_than.is_some(), "--older-than"),
            (self.stopped_older_than.is_some(), "--stopped-older-than"),
            (self.cache_older_than.is_some(), "--cache-older-than"),
        ];
        let mut given = options.into_iter().filter(|(is_given, _)| *is_given);
        given.next().map(|(_, name)| name)
    }
}
