use deepwash_core::exec::list_commands_at_work;
use deepwash_core::sanitize::clean_text;

pub const LEFT_AT_ONCE: &str = "Stopped at once. 'deepwash history' shows what was being removed.";

pub fn say_what_goes_on() -> String {
    let commands = list_commands_at_work().into_iter();
    let lines = commands.map(|command| {
        let command = clean_text(command.as_ref());
        format!("This command is never cut, and goes on without Deepwash: {command}\n")
    });
    lines.collect()
}
