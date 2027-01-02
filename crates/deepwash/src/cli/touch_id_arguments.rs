use clap::Subcommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum TouchIdAction {
    #[command(about = "Say whether sudo asks for Touch ID, and where that is written")]
    Status,
    #[command(
        about = "Show the new file, or write it with --apply, so that sudo asks for Touch ID first"
    )]
    Enable,
    #[command(
        about = "Show the file without the line of Deepwash, or write it with --apply, so that sudo asks for the password only"
    )]
    Disable,
}
