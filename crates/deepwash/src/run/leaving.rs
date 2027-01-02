use deepwash_core::exec::find_command_at_work;
use deepwash_core::sanitize::clean_text;

pub const LEFT_AT_ONCE: &str = "Stopped at once. 'deepwash history' shows what was being removed.";

pub fn say_what_goes_on() -> String {
    let command = find_command_at_work();
    command.map_or(String::new(), |command| {
        let command = clean_text(command.as_ref());
        format!("This command is never cut, and goes on without Deepwash: {command}\n")
    })
}
