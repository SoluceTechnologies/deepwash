use clap::Parser;

#[derive(Parser)]
#[command(
    name = "deepwash",
    version,
    about = "Clean your machine, including Docker resources"
)]
struct Cli {}

fn main() {
    Cli::parse();
}
