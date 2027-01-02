use super::{Cli, Command, Global, can_be_applied, writes_the_journal};

pub fn find_conflict(cli: &Cli) -> Option<String> {
    let global = &cli.global;
    if let Some(option) = find_option_without_effect(cli.command.as_ref(), global) {
        return Some(match &cli.command {
            Some(command) => {
                let name = command.name();
                format!("{option} has no effect on '{name}'. Run 'deepwash {name}' without it")
            }
            None => format!("{option} needs a command, such as 'deepwash purge {option}'"),
        });
    }
    if global.yes && !global.apply {
        return Some(
            "--yes only works with --apply. Add --apply, or leave --yes out to only see the list"
                .into(),
        );
    }
    match &cli.command {
        Some(Command::Docker(arguments)) => arguments.find_conflict(global.apply),
        Some(Command::Completion { .. }) if global.json => {
            Some("a completion script has no JSON form. Run it without --json".into())
        }
        _ => None,
    }
}

fn find_option_without_effect(command: Option<&Command>, global: &Global) -> Option<&'static str> {
    let can_be_applied = command.is_some_and(|command| can_be_applied(command.name()));
    let writes_the_journal = command.is_some_and(|command| writes_the_journal(command.name()));
    let options = [
        (global.dry_run && !can_be_applied, "--dry-run"),
        (global.apply && !can_be_applied, "--apply"),
        (global.yes && !can_be_applied, "--yes"),
        (global.no_journal && !writes_the_journal, "--no-journal"),
    ];
    let mut given = options
        .into_iter()
        .filter(|(is_without_effect, _)| *is_without_effect);
    given.next().map(|(_, name)| name)
}
