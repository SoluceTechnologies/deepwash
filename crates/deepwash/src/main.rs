use clap::Parser;

/// Clean your machine, including Docker resources.
#[derive(Parser)]
#[command(name = "deepwash", version)]
struct Cli {}

fn main() {
    Cli::parse();
}
