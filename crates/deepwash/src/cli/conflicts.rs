use super::{Cli, Command, Global};

pub fn find_conflict(cli: &Cli) -> Option<String> {
    let global = &cli.global;
    if !matches!(
        cli.command,
        Some(
            Command::Clean(_)
                | Command::Docker(_)
                | Command::Installer(_)
                | Command::Purge(_)
                | Command::Uninstall(_)
        )
    ) && let Some(option) = find_removal_option(global)
    {
        return Some(match &cli.command {
            Some(command) => {
                let name = command.name();
                format!("{option} has no effect on '{name}'. Run 'deepwash {name}' without it")
            }
            None => format!("{option} needs a command, such as 'deepwash purge {option}'"),
        });
    }
    if global.yes && !global.apply {
        return Some("--yes only works with --apply. Add --apply to remove, or leave --yes out to only see the list".into());
    }
    match &cli.command {
        Some(Command::Docker(arguments)) => arguments.find_conflict(global.apply),
        Some(Command::Completion { .. }) if global.json => {
            Some("a completion script has no JSON form. Run it without --json".into())
        }
        _ => None,
    }
}

fn find_removal_option(global: &Global) -> Option<&'static str> {
    let options = [
        (global.dry_run, "--dry-run"),
        (global.apply, "--apply"),
        (global.yes, "--yes"),
        (global.no_journal, "--no-journal"),
    ];
    let mut given = options.into_iter().filter(|(is_given, _)| *is_given);
    given.next().map(|(_, name)| name)
}
